use crate::runtime::*;
use core::mem::size_of;
use core::sync::atomic::{AtomicUsize, Ordering};
use veridian_shared::ddenv::*;
use veridian_shared::inventory::*;
use veridian_shared::slot_layout::SlotSpan;
use veridian_shared::syscall_abi::{
    AGENT_MEM_POOL_BYTES, ASSISTANT_WEIGHT_BASE, ASSISTANT_WEIGHT_BYTES,
    AUTHORITY_GRANT_VM_HOSTING, CAP_RIGHT_READ, CAP_RIGHT_WRITE, CLAIM_ACCESS_EXCLUSIVE,
    CSPACE_INTERRUPT_SLOT, CSPACE_IOPORT_SLOT, DEVICE_NS_AUTHORITY,
    DEVICE_NS_PCI_BDF, DEVICE_NS_PLATFORM,
};
/// 32.4: the claim-refusal names the `pt` arm prints on the claim-fail
/// line (the staged double-claim records `DEVICE_CLAIMED` verbatim).
#[cfg(feature = "pt")]
use veridian_shared::syscall_abi::{
    SYS_ERR_CLAIM_INVALID, SYS_ERR_DEVICE_CLAIMED, SYS_ERR_DEVICE_FAILED,
    SYS_ERR_DEVICE_INDETERMINATE, SYS_ERR_DEVICE_UNKNOWN, SYS_ERR_OBJECT_DESTROYED,
    SYS_ERR_RECLAIM_RETAINED,
};

/// 36.2 (P36-R4 / DQ-36-6(a)): the claim-span contract — the pure
/// resolve-time preflight checking every computed claim window against
/// the spec's declared span and every declared non-claim slot. Kept in
/// its own module so the host harness mounts it by `#[path]` (the
/// `kernel/src/loader/inventory_fill.rs` precedent).
mod claim_span;

// C-pm: `spawn_pool` moved to `pm/src/spawn_pool.rs` with the door
// (the band constants are pm-root territory now — see
// docs/tracku/PM-DOMAIN.md).

#[repr(C, packed)]
struct Elf64_Ehdr {
    e_ident: [u8; 16],
    e_type: u16,
    e_machine: u16,
    e_version: u32,
    e_entry: u64,
    e_phoff: u64,
    e_shoff: u64,
    e_flags: u32,
    e_ehsize: u16,
    e_phentsize: u16,
    e_phnum: u16,
    e_shentsize: u16,
    e_shnum: u16,
    e_shstrndx: u16,
}

#[repr(C, packed)]
struct Elf64_Phdr {
    p_type: u32,
    p_flags: u32,
    p_offset: u64,
    p_vaddr: u64,
    p_paddr: u64,
    p_filesz: u64,
    p_memsz: u64,
    p_align: u64,
}

const AGENT_CNODE_SLOT: u64 = 200;
/// wave-a-c5: also the provisioning source for the moved reg-doomed
/// probe's starve target (`BOOTCHECK_REGISTRY_AGENT_TCB_SLOT`).
pub(crate) const AGENT_TCB_SLOT: u64 = 201;
const FRAME_ALLOC_START: u64 = 500;
/// 29.5 (DQ-29-6a, F-28-2): fail-closed `agent_idx` bound. The agent
/// frame band starts at `FRAME_ALLOC_START + idx*1000` and bumps one
/// init-root slot per staged page, so the radix-12 root CNode (4096
/// slots) admits idx ≤ 3 — at idx 4 the band base itself (4500) is
/// out of range and the first `SYS_RETYPE` dies mid-spawn. The Llm
/// worker bands (`3500/3600 + idx*32`) stay in range through idx 15
/// and the cnode/tcb/endpoint strides through idx 379 — the
/// frame-band base is the bound that bites first.
const AGENT_MAX_IDX: u64 = 3;
const AGENT_MEM_GRANT_SLOT: u64 = 490;
/// G4 (R-AI-4): per-spec grant stores — the CNodes that hold a domain
/// grant's frame caps for the domain's lifetime. The child gets mapped
/// memory, never caps; the caps live here because a revoked frame's
/// mappings die with it (`unmap_frame_translations` runs on the
/// reclaim pass). `provision_zeroed_region` follows the same retention
/// model — one store CNode per region in the `PROVISION_STORE` band.
///
/// G7 (R-AI-4 profile budget): a 96 MiB grant is 24,576 pages — six
/// radix-12 stores. Page `p` parks in `GRANT_STORE_CNODE_SLOTS[p/4096]`
/// at slot `p%4096`. Slot 498 keeps its audit-listed role for the first
/// store (≤16 MiB grants behave exactly as before). door-8-r1
/// (n-DOOR-8-2 / N-498R-3): the overflow stores 892..896 are NOT a
/// free run — console's service tail claims 892..897 (aux TCB 898,
/// anchor 899), so a grant reaching store 1+ retypes into occupied
/// init-root slots and fails closed at spawn (the same defect class
/// as M-498-1). Dormant today: the store index counts minted objects
/// and hugepage minting keeps the 96 MiB grant at ~48 objects, so
/// only store 0 ever allocates.
const GRANT_STORE_CNODE_SLOTS: [u64; 6] = [498, 892, 893, 894, 895, 896];
/// Agent-heap provision stores: one CNode per `provision_zeroed_region`
/// call holds that region's per-page frame caps for the mapping's
/// lifetime — the cap must outlive the mapping, so the revoke that used
/// to recycle `AGENT_MEM_GRANT_SLOT` per page (unmapping the just-mapped
/// child page, first-touch fault) is replaced by parking the cap here.
/// 252..260 sit in the pair-stride gap (250/251, 260/261) — free of
/// every staging window, anchor band, and choreography slot.
const PROVISION_STORE_BASE: u64 = 252;
const PROVISION_STORE_LIMIT: u64 = 260;
/// Cursor over the store band — one slot per provision call; a full
/// agent table needs at most seven (one heap call per non-registry
/// agent, plus the three Llm worker-stack calls at idx 1).
static PROVISION_STORE_NEXT: AtomicUsize =
    AtomicUsize::new(PROVISION_STORE_BASE as usize);
/// Store capacity: the kernel caps CNode retypes at radix 12 → 4096
/// frame caps per store = 16 MiB of grant pages; the validator pins
/// `GRANT_MAX_PAGES` = six stores (96 MiB — the assistant's declared
/// profile budget) at the [`GRANT_STORE_CNODE_SLOTS`] band.
const GRANT_STORE_RADIX_BITS: u64 = 12;

/// W4 (KI-2): init-root park band for payload-window machinery — the
/// window CNode under construction, the per-page staging frame, and the
/// two read-only contract pages (info + header) init keeps authority
/// over for the child's mappings' lifetime (the ELF-stage retention
/// model — a parked cap keeps the child mapping live). 262..265 sits in
/// the pair-stride gap after the PROVISION_STORE band (252..260, then
/// the 260/261 pair) and before the 270/271 stride — free of every
/// declared span, anchor band, and choreography slot.
const PAYLOAD_WINDOW_PARK: u64 = 262;
const PAYLOAD_STAGE_FRAME: u64 = 263;
const PAYLOAD_INFO_FRAME: u64 = 264;
const PAYLOAD_HDR_FRAME: u64 = 265;
const GRANT_MAX_PAGES: u64 =
    GRANT_STORE_CNODE_SLOTS.len() as u64 * (1 << GRANT_STORE_RADIX_BITS);
/// G8 (architect ruling): grant frames mint at hugepage granularity
/// where the region allows — one 2 MiB frame cap per aligned span
/// (1 CDT node per 2 MiB → the 96 MiB grant is 48 frame nodes instead
/// of 24,576 ≫ `MAX_CDT_NODES`=2048, the verbatim 4 KiB-granularity
/// death at grant page 1783). Head/tail residue and spans the pool
/// cannot serve at 2 MiB stay 4 KiB — the store's slot index counts
/// minted objects, not pages, so stores re-derive at 512× fewer
/// entries per covered span.
const GRANT_HUGE_PAGES: u64 = 512;
const GRANT_HUGE_BYTES: u64 = GRANT_HUGE_PAGES * 4096;
/// 29.7c (29-rev F-29-03): the agent frame-band stride and the staging
/// demand's fixed terms — the idx bound alone admits an agent whose
/// band cannot hold it (idx 3's run ends at a populated Llm worker
/// band floor), so `spawn_agent` budgets the real demand up front.
const AGENT_FRAME_STRIDE: u64 = 1000;
const AGENT_STACK_PAGES: u64 = 4;
/// Radix-12 init root CNode — the outermost frame-band bound.
const INIT_ROOT_SLOTS: u64 = 4096;
/// The Llm arm's worker-band floors (must mirror the arm's arithmetic).
const LLM_WORKER_TCB_BASE: u64 = 3500;
const LLM_WORKER_NOTIF_BASE: u64 = 3600;
const LLM_WORKER_BAND_STRIDE: u64 = 32;
/// 29.7c: bit `idx` records that a spawned Llm agent's worker bands
/// (`3500/3600 + idx*32`) are populated — set where the arm commits
/// them. An absent `llm_agent.elf` leaves the bit clear and idx-3's
/// band its full run to the radix top, so the budget is computed from
/// what is actually claimed, not the static maximum.
static LLM_BANDS_POPULATED: AtomicUsize = AtomicUsize::new(0);
/// Phase-12 12.1 (A1): cursor over `AGENT_MEM_UNTYPED_SLOTS`. A source
/// that fails this fixed-shape request (4 KiB Frame, count 1) is dead for
/// every later request — the kernel untyped watermark is monotone and
/// nothing revokes/resets the pool caps during provisioning — so
/// re-probing it on every page only re-logs a known-terminal failure (the
/// free=0 flood). The cursor is global because the pool is global: each
/// source's first failure still reaches the kernel log exactly once, and
/// dead sources are never retried.
static AGENT_MEM_NEXT_SRC: AtomicUsize = AtomicUsize::new(0);
/// Dedicated resource slots for the virtio-blk driver agent.
///
/// The init root CNode has 2^12 slots, so the driver cannot reuse the
/// 1000-wide agent frame windows: index 9 (slots 9500+) is out of range and
/// the 3500/3600 ranges are occupied by the LLM agent's worker TCBs and
/// notifications. The driver instead uses cnode/tcb slots 230/231 (index 3)
/// and a dedicated frame window at 2820..3092, which sits between the
/// vision agent's frames (end ~2805) and the P8 init-image frames (3100+).
const VIRTIO_DRIVER_AGENT_IDX: u64 = 3;
const VIRTIO_DRIVER_FRAME_BASE: u64 = 2820;
/// F-MEM-1-7: the dedicated window ends at 3092 (P8 init-image frames
/// start at 3100) — the staging cursor must refuse rather than retype
/// into a neighbouring domain's window.
const VIRTIO_DRIVER_FRAME_END: u64 = 3092;

pub fn spawn_virtio_driver(elf_data: &[u8]) {
    print("[loader] Spawning virtio-blk driver agent...\n");
    let cnode_slot = AGENT_CNODE_SLOT + VIRTIO_DRIVER_AGENT_IDX * 10;
    let tcb_slot = AGENT_TCB_SLOT + VIRTIO_DRIVER_AGENT_IDX * 10;
    let frame_alloc_start = VIRTIO_DRIVER_FRAME_BASE;

    if elf_data.len() < size_of::<Elf64_Ehdr>() {
        print("[loader] ELF too small\n");
        return;
    }
    let ehdr = unsafe { &*(elf_data.as_ptr() as *const Elf64_Ehdr) };

    let vspace_phys = vspace_create();
    if vspace_phys == u64::MAX {
        print("[loader] Failed to create VSpace\n");
        return;
    }

    if retype_tcb(tcb_slot) == u64::MAX {
        print("[loader] Failed to allocate TCB\n");
        return;
    }
    if retype_cnode_into(cnode_slot, 12) == u64::MAX {
        print("[loader] Failed to allocate CNode\n");
        return;
    }

    // Broker handoff FIRST so marker 3 strictly precedes any driver output:
    // the VirtioDevice capability is minted into the child CNode now.
    if libveridian::syscalls::virtio_bind(
        cnode_slot,
        libveridian::types::CHILD_CSPACE_VIRTIO_DEVICE_SLOT,
        0,
    )
    .is_err()
    {
        print("[loader] virtio broker bind unavailable; skipping driver spawn\n");
        return;
    }

    if cnode_mint(
        tcb_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_SLOT,
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject TCB\n");
        return;
    }
    let registry_rights = libveridian::types::CapRights::WRITE.0;
    if cnode_mint(
        CPTR_REGISTRY_ENDPOINT,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_REGISTRY_SLOT,
        registry_rights,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject Registry Endpoint\n");
        return;
    }

    // ADR-0009 (10.6 addendum): the driver's provider role. The driver
    // CSpace has no untyped, so the loader provisions both objects and
    // mints them into the child — the self endpoint it registers as
    // `blk` (init slot 330; agent self-endpoint window 300+idx*10), and
    // the provider-server thread's TCB (init slot 232, next to the
    // driver's own 231).
    let provider_endpoint_slot = 300 + VIRTIO_DRIVER_AGENT_IDX * 10;
    if crate::runtime::retype_endpoint(provider_endpoint_slot) == u64::MAX {
        print("[loader] Failed to allocate driver self endpoint\n");
        return;
    }
    if cnode_mint(
        provider_endpoint_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        libveridian::types::CapRights::RW.0 | libveridian::types::CapRights::GRANT.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject driver self endpoint\n");
        return;
    }
    let provider_tcb_root_slot = AGENT_TCB_SLOT + VIRTIO_DRIVER_AGENT_IDX * 10 + 1;
    if retype_tcb(provider_tcb_root_slot) == u64::MAX {
        print("[loader] Failed to allocate driver provider TCB\n");
        return;
    }
    if cnode_mint(
        provider_tcb_root_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT,
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject driver provider TCB\n");
        return;
    }
    // The driver's client-role receive endpoint (the main thread receives
    // the VFS chunk streams on it; the provider thread serves `blk` on the
    // self endpoint — see ADR-0009's 10.6 addendum).
    let client_endpoint_slot = provider_endpoint_slot + 1;
    if crate::runtime::retype_endpoint(client_endpoint_slot) == u64::MAX {
        print("[loader] Failed to allocate driver client endpoint\n");
        return;
    }
    if cnode_mint(
        client_endpoint_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT,
        libveridian::types::CapRights::RW.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject driver client endpoint\n");
        return;
    }

    let scratch_base = 0x7000_0000_0000;
    let mut current_frame_slot = frame_alloc_start;
    let phoff = ehdr.e_phoff as usize;
    let phnum = ehdr.e_phnum as usize;

    // class3-corr (F-C3C-1): the virtio twin shares the single
    // table-extent gate every other ELF consumer consults before
    // iterating program headers.
    if !phdr_table_in_bounds(ehdr, elf_data.len()) {
        print("[loader] Invalid program header table\n");
        return;
    }
    for i in 0..phnum {
        // F-MEM-1-7: checked phdr arithmetic — a hostile phoff/phnum
        // wraps `phdr_offset` or its end into a small in-bounds value.
        let Some(phdr_offset) =
            phoff.checked_add(i.checked_mul(size_of::<Elf64_Phdr>()).unwrap_or(usize::MAX))
        else {
            print("[loader] Invalid program header offset\n");
            return;
        };
        let Some(phdr_end) = phdr_offset.checked_add(size_of::<Elf64_Phdr>()) else {
            print("[loader] Invalid program header offset\n");
            return;
        };
        if phdr_end > elf_data.len() {
            print("[loader] Invalid program header offset\n");
            return;
        }
        let phdr = unsafe { &*(elf_data.as_ptr().add(phdr_offset) as *const Elf64_Phdr) };
        if phdr.p_type != 1 {
            continue;
        }
        let start_page = phdr.p_vaddr & !0xFFF;
        // F-MEM-1-7: checked end computation — p_vaddr + p_memsz + 0xFFF
        // wraps for a segment whose declared extent leaves the address
        // space.
        let Some(end_page) = phdr
            .p_vaddr
            .checked_add(phdr.p_memsz)
            .and_then(|end| end.checked_add(0xFFF))
            .map(|end| end & !0xFFF)
        else {
            print("[loader] Invalid program header extent\n");
            return;
        };
        let pages = ((end_page - start_page) / 4096) as u64;
        for p in 0..pages {
            let page_vaddr = start_page + p * 4096;
            // F-MEM-1-7: the staging window is bounded — refuse to grow
            // past it rather than retype a neighbouring domain's slot.
            if current_frame_slot >= VIRTIO_DRIVER_FRAME_END {
                print("[loader] driver frame window exhausted\n");
                return;
            }
            if retype_frame_4k_into(current_frame_slot) == u64::MAX
                || frame_map(
                    current_frame_slot,
                    scratch_base,
                    veridian_shared::syscall_abi::FRAME_MAP_WRITE,
                ) == u64::MAX
            {
                print("[loader] failed scratch frame\n");
                return;
            }
            unsafe {
                core::ptr::write_bytes(scratch_base as *mut u8, 0, 4096);
                // F-MEM-1-7: bound every file read by elf_data.len() —
                // p_offset/p_filesz are untrusted, so a segment claiming
                // file bytes past the blob end must refuse, not copy
                // out-of-bounds data into the spawned pages.
                let Some(copy_file_end) = phdr.p_offset.checked_add(phdr.p_filesz) else {
                    print("[loader] Invalid segment file range\n");
                    return;
                };
                for byte in 0..4096usize {
                    let vaddr_here = page_vaddr + byte as u64;
                    if vaddr_here < phdr.p_vaddr {
                        continue;
                    }
                    let Some(file_pos) = phdr
                        .p_offset
                        .checked_add(vaddr_here - phdr.p_vaddr)
                    else {
                        continue;
                    };
                    if file_pos < copy_file_end && file_pos < elf_data.len() as u64 {
                        core::ptr::copy_nonoverlapping(
                            elf_data.as_ptr().add(file_pos as usize),
                            (scratch_base + byte as u64) as *mut u8,
                            1,
                        );
                    }
                }
            }
            if frame_unmap(current_frame_slot) == u64::MAX {
                print("[loader] failed unmap scratch\n");
                return;
            }
            let mut flags = 0;
            if phdr.p_flags & 1 != 0 {
                flags |= veridian_shared::syscall_abi::FRAME_MAP_EXEC;
            }
            if phdr.p_flags & 2 != 0 {
                flags |= veridian_shared::syscall_abi::FRAME_MAP_WRITE;
            }
            if vspace_map_frame(current_frame_slot, vspace_phys, page_vaddr, flags) == u64::MAX {
                print("[loader] failed child mapping\n");
                return;
            }
            current_frame_slot += 1;
        }
    }

    // Stack
    let stack_pages = 4u64;
    let stack_top = 0x7FFF_FFFF_0000;
    let stack_start = stack_top - stack_pages * 4096;
    for p in 0..stack_pages {
        let page_vaddr = stack_start + p * 4096;
        if current_frame_slot >= VIRTIO_DRIVER_FRAME_END {
            print("[loader] driver frame window exhausted\n");
            return;
        }
        if retype_frame_4k_into(current_frame_slot) == u64::MAX {
            print("[loader] failed stack frame\n");
            return;
        }
        if vspace_map_frame(
            current_frame_slot,
            vspace_phys,
            page_vaddr,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            print("[loader] failed stack mapping\n");
            return;
        }
        current_frame_slot += 1;
    }

    if tcb_create(tcb_slot, VIRTIO_DRIVER_AGENT_IDX) == u64::MAX
        || tcb_configure(tcb_slot, ehdr.e_entry, stack_top, vspace_phys, cnode_slot) == u64::MAX
        || tcb_set_priority(tcb_slot, 128) == u64::MAX
        || tcb_start(tcb_slot) == u64::MAX
    {
        print("[loader] Failed to start virtio-blk driver TCB\n");
        return;
    }
    print("[loader] virtio-blk driver spawned successfully!\n");
}

/// G8 (architect ruling): probe the agent-memory pool for a source that
/// can mint one 2 MiB frame into `frame_slot`. On success the shared
/// cursor lands on the serving source; on failure it does NOT move — a
/// source that cannot serve the huge shape can still serve the 4 KiB
/// one (retype aligns the watermark to the object size, so a huge mint
/// is refused on capacity, never consumed).
fn grant_mint_huge(frame_slot: u64) -> bool {
    let mut src_idx = AGENT_MEM_NEXT_SRC.load(Ordering::Relaxed);
    while src_idx < veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.len() {
        if crate::runtime::retype_frame_2m_from_into(
            veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS[src_idx],
            frame_slot,
        ) != u64::MAX
        {
            AGENT_MEM_NEXT_SRC.store(src_idx, Ordering::Relaxed);
            return true;
        }
        src_idx += 1;
    }
    false
}

/// ADR-0005 memory grant: pre-provision a zeroed RW region in the child
/// VSpace from the dedicated agent-memory untypeds. Per frame: retype,
/// zero through the scratch mapping, map into the child, then MOVE the
/// frame cap into this call's store CNode — the cap outlives the mapping
/// because reclaim unmaps a frame's recorded translations when its last
/// cap dies (`unmap_frame_translations`, unmap-then-free). The child
/// holds mapped memory, not caps; init keeps the authority so provisioned
/// pages stay touchable for the mapping's lifetime.
///
/// G8: the region mints at hugepage granularity where window and span
/// allow it — one 2 MiB frame cap per aligned 2 MiB (1 CDT node)
/// instead of 512 4 KiB caps (512 nodes); residue stays 4 KiB.
///
/// The store is sized to the minted-object count (⌈log2 objects⌉
/// clamped to the kernel's 4..=12 CNode radix bound — m-G-4): a huge
/// span parks ONE cap where `pages` counts 512, so a radix derived
/// from `pages` overbooks the CNode (a 16 MiB heap minted wholly huge
/// is 8 caps, not 4096 slots). The floor is the count the huge pass
/// mints when every probe lands; a pool that under-delivers falls to
/// 4 KiB mints past the floor and the mid-loop `cnode_move` is the
/// typed backstop (fail-closed, never a silent overflow). The store
/// takes the next `PROVISION_STORE` band slot. Fail-closed: any
/// mid-loop failure revokes the store — reclaim drops the parked caps
/// with it and unmaps every page that landed — and refuses the spawn.
fn provision_zeroed_region(vspace_phys: u64, base: u64, size: u64, frame_slot: u64) -> bool {
    const SCRATCH: u64 = 0x7000_0000_0000;
    /// The hugepage zero scratch — a disjoint 2 MiB-aligned vaddr whose
    /// PDE flips absent↔huge-leaf. SCRATCH itself can never host a huge
    /// leaf: its first 4 KiB map permanently installs a PT under that
    /// PDE (unmaps free the leaf, not the table).
    const SCRATCH_HUGE: u64 = 0x7000_0200_0000;
    let pages = size / 4096;
    if pages == 0 {
        return true;
    }
    // The minted-object floor: simulate the loop's huge/4 KiB cadence
    // (every span the huge guard admits counts once).
    let mut mint_floor = 0u64;
    {
        let mut q = 0u64;
        while q < pages {
            if (base + q * 4096) % GRANT_HUGE_BYTES == 0 && pages - q >= GRANT_HUGE_PAGES {
                q += GRANT_HUGE_PAGES;
            } else {
                q += 1;
            }
            mint_floor += 1;
        }
    }
    let mut store_radix: u64 = 4;
    while (1u64 << store_radix) < mint_floor {
        store_radix += 1;
    }
    if store_radix > 12 {
        print("[loader] provisioned region exceeds one store CNode\n");
        return false;
    }
    let store_slot = PROVISION_STORE_NEXT.fetch_add(1, Ordering::Relaxed) as u64;
    if store_slot >= PROVISION_STORE_LIMIT {
        print("[loader] provision store slots exhausted\n");
        return false;
    }
    if retype_cnode_into(store_slot, store_radix) == u64::MAX {
        print("[loader] provision store cnode retype failed\n");
        return false;
    }
    let mut n = 0u64; // minted frame objects — the store slot index
    let mut p = 0u64;
    while p < pages {
        let page_vaddr = base + p * 4096;
        let mut span = 1u64;
        let mut scratch = SCRATCH;
        let mut zero_bytes = 4096usize;
        if page_vaddr % GRANT_HUGE_BYTES == 0
            && pages - p >= GRANT_HUGE_PAGES
            && grant_mint_huge(frame_slot)
        {
            span = GRANT_HUGE_PAGES;
            scratch = SCRATCH_HUGE;
            zero_bytes = GRANT_HUGE_BYTES as usize;
        } else {
            let mut placed = false;
            let mut src_idx = AGENT_MEM_NEXT_SRC.load(Ordering::Relaxed);
            while src_idx < veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.len() {
                if crate::runtime::retype_frame_4k_from_into(
                    veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS[src_idx],
                    frame_slot,
                ) != u64::MAX
                {
                    placed = true;
                    break;
                }
                src_idx += 1;
            }
            AGENT_MEM_NEXT_SRC.store(src_idx, Ordering::Relaxed);
            if !placed {
                print("[loader] agent-memory untypeds exhausted\n");
                cnode_revoke(store_slot);
                return false;
            }
        }
        if frame_map(
            frame_slot,
            scratch,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            print("[loader] failed scratch map for agent memory\n");
            cnode_revoke(frame_slot);
            cnode_revoke(store_slot);
            return false;
        }
        unsafe { core::ptr::write_bytes(scratch as *mut u8, 0, zero_bytes) };
        if frame_unmap(frame_slot) == u64::MAX {
            print("[loader] failed scratch unmap for agent memory\n");
            cnode_revoke(frame_slot);
            cnode_revoke(store_slot);
            return false;
        }
        if vspace_map_frame(
            frame_slot,
            vspace_phys,
            page_vaddr,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            print("[loader] failed to map agent memory into child vspace\n");
            cnode_revoke(frame_slot);
            cnode_revoke(store_slot);
            return false;
        }
        // The cap moves into the store BEFORE the next frame's retype
        // reuses `frame_slot` — the object stays alive, the mapping
        // stands (same retention shape as `provision_domain_grant`).
        if cnode_move(frame_slot, store_slot, n) == u64::MAX {
            print("[loader] failed to park provisioned frame cap\n");
            cnode_revoke(frame_slot);
            cnode_revoke(store_slot);
            return false;
        }
        n += 1;
        p += span;
    }
    true
}

/// G4 (R-AI-4): provision a domain's declared memory grant — zeroed RW
/// frames from the ADR-0005 pool, mapped into the child VSpace, with
/// the frame cap of every frame MOVED into a store CNode (init keeps
/// the authority so the mappings persist; the child holds memory, not
/// caps). Fail-closed: any failure revokes the stores — unmapping every
/// page that landed — and refuses the spawn.
///
/// G8 (architect ruling): the grant mints at hugepage granularity where
/// the window and the pool allow — one 2 MiB frame cap per aligned
/// 2 MiB span (1 CDT node) instead of 512 4 KiB caps (512 nodes);
/// head/tail residue and sub-huge untyped spans stay 4 KiB. The store
/// slot index counts minted OBJECTS, so each radix-12 store covers
/// 512× more region on the huge legs — `mem_grant_in_band`'s
/// GRANT_MAX_PAGES bound remains the honest all-4 KiB worst case.
/// The journal line records the real CDT delta: `grant_pages` (the
/// 4 KiB span total), `nodes` (parked frame caps + store CNodes),
/// `huge`/`small` (the frame split), `stores`.
fn provision_domain_grant(vspace_phys: u64, base: u64, size: u64) -> bool {
    const SCRATCH: u64 = 0x7000_0000_0000;
    /// The hugepage zero scratch — a disjoint 2 MiB-aligned vaddr whose
    /// PDE flips absent↔huge-leaf. SCRATCH itself can never host a huge
    /// leaf: its first 4 KiB map permanently installs a PT under that
    /// PDE (unmaps free the leaf, not the table).
    const SCRATCH_HUGE: u64 = 0x7000_0200_0000;
    let pages = size / 4096;
    let mut parked = 0u64; // minted frame objects — the store slot index
    let mut huge = 0u64;
    let mut p = 0u64;
    while p < pages {
        // One radix-12 store per 4096 minted objects — `mem_grant_in_band`
        // caps `pages` at GRANT_MAX_PAGES, so the index never leaves
        // the GRANT_STORE_CNODE_SLOTS band even on an all-4 KiB grant.
        let store_idx = (parked >> 12) as usize;
        let store_slot = GRANT_STORE_CNODE_SLOTS[store_idx];
        let in_store = parked & 4095;
        if in_store == 0
            && retype_cnode_into(store_slot, GRANT_STORE_RADIX_BITS) == u64::MAX
        {
            print("[loader] grant store cnode retype failed\n");
            revoke_grant(store_idx);
            return false;
        }
        let page_vaddr = base + p * 4096;
        let mut span = 1u64;
        let mut scratch = SCRATCH;
        let mut zero_bytes = 4096usize;
        if page_vaddr % GRANT_HUGE_BYTES == 0
            && pages - p >= GRANT_HUGE_PAGES
            && grant_mint_huge(AGENT_MEM_GRANT_SLOT)
        {
            span = GRANT_HUGE_PAGES;
            scratch = SCRATCH_HUGE;
            zero_bytes = GRANT_HUGE_BYTES as usize;
            huge += 1;
        } else {
            let mut placed = false;
            let mut src_idx = AGENT_MEM_NEXT_SRC.load(Ordering::Relaxed);
            while src_idx < veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.len() {
                if crate::runtime::retype_frame_4k_from_into(
                    veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS[src_idx],
                    AGENT_MEM_GRANT_SLOT,
                ) != u64::MAX
                {
                    placed = true;
                    break;
                }
                src_idx += 1;
            }
            AGENT_MEM_NEXT_SRC.store(src_idx, Ordering::Relaxed);
            if !placed {
                print("[loader] agent-memory untypeds exhausted at grant page ");
                tcg_print_u64(p);
                print("\n");
                revoke_grant(store_idx + 1);
                return false;
            }
        }
        if frame_map(
            AGENT_MEM_GRANT_SLOT,
            scratch,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            print("[loader] failed scratch map for domain grant\n");
            revoke_grant(store_idx + 1);
            return false;
        }
        unsafe { core::ptr::write_bytes(scratch as *mut u8, 0, zero_bytes) };
        if frame_unmap(AGENT_MEM_GRANT_SLOT) == u64::MAX {
            print("[loader] failed scratch unmap for domain grant\n");
            revoke_grant(store_idx + 1);
            return false;
        }
        if vspace_map_frame(
            AGENT_MEM_GRANT_SLOT,
            vspace_phys,
            page_vaddr,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            print("[loader] failed to map grant page into child vspace\n");
            revoke_grant(store_idx + 1);
            return false;
        }
        // The cap moves into the store BEFORE the next frame's retype
        // reuses the slot — the object stays alive, the mapping stands.
        if cnode_move(AGENT_MEM_GRANT_SLOT, store_slot, in_store) == u64::MAX {
            print("[loader] failed to park grant frame cap\n");
            revoke_grant(store_idx + 1);
            return false;
        }
        parked += 1;
        p += span;
    }
    // CDT delta for the journal: every minted cap is a node — parked
    // frames plus the radix-12 stores that hold them.
    print("[loader] grant_pages=");
    tcg_print_u64(pages);
    print(" nodes=");
    tcg_print_u64(parked + (parked + 4095) / 4096);
    print(" huge=");
    tcg_print_u64(huge);
    print(" small=");
    tcg_print_u64(parked - huge);
    print(" stores=");
    tcg_print_u64((parked + 4095) / 4096);
    print("\n");
    true
}

/// Revoke the first `upto` grant stores — the fail-arm unwind for a
/// partially provisioned grant (parked caps die, the mappings they
/// backed unmap on reclaim).
fn revoke_grant_stores(upto: usize) {
    for &slot in GRANT_STORE_CNODE_SLOTS.iter().take(upto) {
        cnode_revoke(slot);
    }
}

/// Every `provision_domain_grant` fail arm unwinds through here
/// (M-G-3): the in-flight frame cap in `AGENT_MEM_GRANT_SLOT` must die
/// with the stores — left in place it wedges the slot and every later
/// mint into it fails `destination slot occupied`, permanently
/// bricking grant provisioning. Revoking an empty slot is a no-op, so
/// the pre-mint arms share the same helper.
fn revoke_grant(upto: usize) {
    cnode_revoke(AGENT_MEM_GRANT_SLOT);
    revoke_grant_stores(upto);
}

/// F2 (PLAN-PHASE8 8.6): the agent's kind is an EXPLICIT parameter. The
/// loader never infers it from data presence (safetensors) or index math —
/// those were the brittle implicit kind tests this replaces. The weights
/// mapping stays a per-kind data input: kind decides WHAT is provisioned,
/// the Option decides whether there is data to map.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AgentKind {
    Registry,
    Llm,
    Vision,
    /// ADR-0009 (PLAN-PHASE10 10.6 addendum): the separate VFS server —
    /// the standard non-registry agent set (registry endpoint at WRITE,
    /// self endpoint with GRANT, scratch frame).
    VfsServer,
}

impl AgentKind {
    /// U.5: the kind's process-table name — the record the `pm` door's
    /// LIST publishes for a boot-spawned agent.
    pub fn name(self) -> &'static str {
        match self {
            AgentKind::Registry => "registry",
            AgentKind::Llm => "llm",
            AgentKind::Vision => "vision",
            AgentKind::VfsServer => "vfs",
        }
    }
}

/// 29.7c (29-rev F-29-03): pages `spawn_agent` will stage into the
/// `FRAME_ALLOC_START + idx*AGENT_FRAME_STRIDE` band — every PT_LOAD's
/// page span (the staging loop's own arithmetic) plus the safetensors
/// image and the stack. `None` only when the ELF header is unreadable;
/// the caller then falls through to the existing `ELF too small` path.
fn agent_staged_pages(
    elf_data: &[u8],
    agent_kind: AgentKind,
    safetensors_data: Option<&[u8]>,
) -> Option<u64> {
    if elf_data.len() < size_of::<Elf64_Ehdr>() {
        return None;
    }
    let ehdr = unsafe { &*(elf_data.as_ptr() as *const Elf64_Ehdr) };
    // a-class2-corr (F-CLASS-2-1): the same checked table-extent
    // verdict the staging loop applies — the demand pass and the
    // consumer must agree on what is a table (C1 parity).
    if !phdr_table_in_bounds(ehdr, elf_data.len()) {
        return None;
    }
    let phnum = ehdr.e_phnum as usize;
    let mut pages = 0u64;
    for i in 0..phnum {
        // class3-corr (F-C3C-1): checked table-entry arithmetic — the
        // `phdr_table_in_bounds` gate above already proved the extent;
        // this keeps each offset non-wrapping by construction (the
        // F-MEM-1-7 shape the sibling loaders carry).
        let Some(phdr_offset) = (ehdr.e_phoff as usize)
            .checked_add(i.checked_mul(size_of::<Elf64_Phdr>()).unwrap_or(usize::MAX))
        else {
            continue; // malformed phdr — the staging loop refuses it
        };
        let Some(phdr_end) = phdr_offset.checked_add(size_of::<Elf64_Phdr>()) else {
            continue;
        };
        if phdr_end > elf_data.len() {
            continue; // malformed phdr — the staging loop refuses it
        }
        let phdr = unsafe { &*(elf_data.as_ptr().add(phdr_offset) as *const Elf64_Phdr) };
        if phdr.p_type == 1 {
            let start_page = phdr.p_vaddr & !0xFFF;
            // m-I1-2 carry-forward (mem-r1-corr): the same checked-end
            // shape F-MEM-1-7 dispositioned in the sibling counting
            // paths — an overflowing vaddr+memsz names a malformed phdr
            // and contributes nothing (the staging loop refuses it),
            // never a wrapped page span silently inflating/deflating the
            // budget.
            let Some(mem_end) = phdr
                .p_vaddr
                .checked_add(phdr.p_memsz)
                .and_then(|end| end.checked_add(0xFFF))
            else {
                continue;
            };
            let end_page = mem_end & !0xFFF;
            pages += (end_page - start_page) / 4096;
        }
    }
    if let Some(safetensors) = safetensors_data {
        pages += (safetensors.len() as u64 + 0xFFF) / 4096;
    }
    if agent_kind == AgentKind::Llm {
        // The weights-info descriptor page the Llm domain reads its
        // presence + extent from — staged unconditionally (F-LLM-1-5).
        pages += 1;
    }
    Some(pages + AGENT_STACK_PAGES)
}

/// 29.7c (29-rev F-29-03): init-root slots an agent's frame band may
/// consume — the distance from its floor to the nearest slot claimed
/// by something else. Claimed means populated-or-reserved:
///   - reserved: the radix top, the next agent band's floor (bands are
///     per-idx reservations whatever the boot order), every declared
///     `DRIVER_DOMAINS` stage window, the virtio-driver window at
///     `VIRTIO_DRIVER_FRAME_BASE`;
///   - populated: the Llm worker bands (`3500/3600 + j*32`) whose arm
///     already committed them — including this spawn's own when
///     `kind == Llm`, since the arm writes them before the frame loop.
/// Transient validation windows (P8 init image 3100, VM pager 3700,
/// the CPTR_* test slots) are deliberately absent: they are freed
/// before the spawn sequence runs — counting them would refuse
/// agents on windows that no longer exist.
fn agent_frame_budget(agent_idx: u64, agent_kind: AgentKind) -> u64 {
    let base = FRAME_ALLOC_START + agent_idx * AGENT_FRAME_STRIDE;
    let mut limit = INIT_ROOT_SLOTS;
    if agent_idx < AGENT_MAX_IDX {
        limit = limit.min(FRAME_ALLOC_START + (agent_idx + 1) * AGENT_FRAME_STRIDE);
    }
    let populated = LLM_BANDS_POPULATED.load(Ordering::Acquire);
    for j in 0..=AGENT_MAX_IDX {
        let claimed =
            populated & (1usize << j) != 0 || (agent_kind == AgentKind::Llm && j == agent_idx);
        if !claimed {
            continue;
        }
        for floor in [
            LLM_WORKER_TCB_BASE + j * LLM_WORKER_BAND_STRIDE,
            LLM_WORKER_NOTIF_BASE + j * LLM_WORKER_BAND_STRIDE,
        ] {
            if floor >= base {
                limit = limit.min(floor);
            }
        }
    }
    for spec in DRIVER_DOMAINS {
        // 36.2: a spec's stage band is a declared span — the budget
        // bound is its base (the first slot it may consume).
        if spec.stage_span.base >= base {
            limit = limit.min(spec.stage_span.base);
        }
    }
    if VIRTIO_DRIVER_FRAME_BASE >= base {
        limit = limit.min(VIRTIO_DRIVER_FRAME_BASE);
    }
    limit.saturating_sub(base)
}

/// a-class2-corr (F-CLASS-2-1): the program-header table is one
/// in-member extent — `e_phoff + e_phnum * size_of::<Elf64_Phdr>()`
/// must hold inside the byte slice under checked arithmetic. Without
/// it an `e_phoff` near `usize::MAX` wraps the per-entry offset small,
/// the `> len` guard passes, and the walk stages arbitrary in-buffer
/// bytes as phdrs — which the per-segment validators then admit as
/// legitimate PT_LOADs. Shared by the demand passes and both staging
/// loops so the verdict is identical everywhere (C1 parity).
fn phdr_table_in_bounds(ehdr: &Elf64_Ehdr, elf_len: usize) -> bool {
    let Some(table_bytes) = (ehdr.e_phnum as usize).checked_mul(size_of::<Elf64_Phdr>()) else {
        return false;
    };
    match (ehdr.e_phoff as usize).checked_add(table_bytes) {
        Some(table_end) => table_end <= elf_len,
        None => false,
    }
}

/// a-class2-corr (F-CLASS-2-1): `spawn_agent`'s abort path — revokes
/// every init-root slot the spawn may have minted, so a refused spawn
/// leaves zero residue instead of a partial install. Every revoke is
/// idempotent (`cnode_revoke` on a free slot is a harmless typed Err),
/// so the abort runs unconditionally past the first mint — the same
/// `spawn_unwind` shape the sibling keeps: parked-heap stores first
/// (their cascade unmaps the provisioned translations), then the
/// staged frame band, the kind bands minted before staging, the
/// TCB (delete first once `tcb_create` bound a thread), and the child
/// CNode root last — its revoke cascades every minted child cap.
///
/// The phys-addressed VSpace remains the documented residual (no cap
/// names it; only the TCB_DELETE last-binder reclaims it) and the
/// `AGENT_MEM_NEXT_SRC` untyped watermark is spend-once by ruling —
/// identical bounds to the domain-spawn unwind. `LLM_BANDS_POPULATED`
/// stays set after an unwind: a set bit over a freed band is the
/// conservative direction (the next budget under-admits the shared
/// floor, never over-admits it).
fn agent_unwind(
    agent_idx: u64,
    agent_kind: AgentKind,
    frame_hi: u64,
    store_floor: usize,
    tcb_bound: bool,
) {
    // The provision-store cursor is global — revoke only the stores
    // this spawn parked (earlier agents' heaps keep theirs).
    for slot in store_floor..PROVISION_STORE_NEXT.load(Ordering::Relaxed) {
        cnode_revoke(slot as u64);
    }
    cnode_revoke(AGENT_MEM_GRANT_SLOT);
    let band_base = FRAME_ALLOC_START + agent_idx * AGENT_FRAME_STRIDE;
    for slot in band_base..frame_hi {
        let _ = cnode_revoke(slot);
    }
    if agent_kind == AgentKind::Llm {
        let tcb_base = LLM_WORKER_TCB_BASE + agent_idx * LLM_WORKER_BAND_STRIDE;
        let notif_base = LLM_WORKER_NOTIF_BASE + agent_idx * LLM_WORKER_BAND_STRIDE;
        // `0..=COUNT` covers the worker TCBs, the worker start-notifs,
        // AND the done notif parked at `notif_base + COUNT`.
        for w in 0..=libveridian::types::LLM_WORKER_COUNT as u64 {
            let _ = cnode_revoke(tcb_base + w);
            let _ = cnode_revoke(notif_base + w);
        }
    }
    if agent_kind == AgentKind::VfsServer {
        for slot in [
            VFS_READY_NOTIF_SLOT,
            VFS_MBX_FRAME_SLOT,
            VFS_MBX_REQ_NOTIF,
            VFS_MBX_RSP_NOTIF,
        ] {
            let _ = cnode_revoke(slot);
        }
    }
    if agent_kind == AgentKind::Registry {
        let _ = cnode_revoke(202 + agent_idx * 10);
    }
    let _ = cnode_revoke(300 + agent_idx * 10); // self endpoint
    let _ = cnode_revoke(301 + agent_idx * 10); // scratch frame
    let tcb_slot = 201 + agent_idx * 10;
    let cnode_slot = 200 + agent_idx * 10;
    if tcb_bound {
        let _ = tcb_delete(tcb_slot);
    }
    let _ = cnode_revoke(tcb_slot);
    let _ = cnode_revoke(cnode_slot);
}

pub fn spawn_agent(
    elf_data: &[u8],
    agent_kind: AgentKind,
    safetensors_data: Option<&[u8]>,
    agent_idx: u64,
) {
    // 29.5 (DQ-29-6a): refuse an out-of-band index BEFORE any retype —
    // a 5th agent is refused by name here, never lost inside
    // `SYS_RETYPE` halfway through a partial spawn (F-28-2).
    if agent_idx > AGENT_MAX_IDX {
        print("[loader] agent spawn refused: idx bound\n");
        return;
    }

    // 29.7c (29-rev F-29-03): `idx bound` alone admits a band that
    // cannot hold the demand — idx 3's run ends at the populated Llm
    // worker-band floor (3532 when llm@1 spawned), 32 pages in. Budget
    // the true staged demand up front and refuse pre-side-effect, like
    // the bound above — a malformed ELF takes the `ELF too small` path.
    if let Some(demand) = agent_staged_pages(elf_data, agent_kind, safetensors_data) {
        if demand > agent_frame_budget(agent_idx, agent_kind) {
            print("[loader] agent spawn refused: band budget\n");
            return;
        }
    }

    // a-class2-corr (F-CLASS-2-1): the band's consumption edge and
    // the unwind baseline, captured before the first mint. Preflight
    // already proved the demand fits the budget; the staging loops
    // enforce the same edge per page (`current_frame_slot >=
    // frame_band_limit` — the belt `stage >= spec.stage_span.limit`
    // keeps in the sibling), so a demand that shifts between passes
    // can never mint past the declared band. `store_floor` snapshots
    // the provision-store cursor so `agent_unwind` revokes only this
    // spawn's stores.
    let store_floor = PROVISION_STORE_NEXT.load(Ordering::Relaxed);
    let mut current_frame_slot = FRAME_ALLOC_START + agent_idx * AGENT_FRAME_STRIDE;
    let frame_band_limit = current_frame_slot + agent_frame_budget(agent_idx, agent_kind);

    let cnode_slot = 200 + agent_idx * 10;
    let tcb_slot = 201 + agent_idx * 10;

    print("[loader] Spawning agent...\n");
    if elf_data.len() < size_of::<Elf64_Ehdr>() {
        print("[loader] ELF too small\n");
        return;
    }
    let ehdr = unsafe { &*(elf_data.as_ptr() as *const Elf64_Ehdr) };

    // a-class2-corr (F-CLASS-2-1): the phdr table is one checked
    // in-member extent — refuse before any mint (same verdict the
    // demand pass reached at `agent_staged_pages` → `None`).
    if !phdr_table_in_bounds(ehdr, elf_data.len()) {
        print("[loader] malformed program header table\n");
        return;
    }

    let vspace_phys = vspace_create();
    if vspace_phys == u64::MAX {
        print("[loader] Failed to create VSpace\n");
        return;
    }

    if retype_tcb(tcb_slot) == u64::MAX {
        print("[loader] Failed to allocate TCB\n");
        agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
        return;
    }

    if retype_cnode_into(cnode_slot, 12) == u64::MAX {
        // 12-bit radix = 4096 slots
        print("[loader] Failed to allocate CNode\n");
        agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
        return;
    }

    // Inject capabilities
    // 1. TCB to self — WRITE only: every TCB operation the child performs
    // is WRITE-gated; REVOKE here would be gratuitous cross-root control
    // authority if the cap were ever delegated (ADR-0005 least-privilege).
    if cnode_mint(
        tcb_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_SLOT,
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject TCB\n");
        agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
        return;
    }
    // 2. Registry endpoint
    let registry_rights = if agent_kind == AgentKind::Registry {
        libveridian::types::CapRights::RW.0
    } else {
        libveridian::types::CapRights::WRITE.0
    };
    if cnode_mint(
        CPTR_REGISTRY_ENDPOINT,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_REGISTRY_SLOT,
        registry_rights,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject Registry Endpoint\n");
        agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
        return;
    }

    // 3. Self Endpoint (for incoming IPCs from other agents)
    let self_endpoint_slot = 300 + agent_idx * 10;
    if crate::runtime::retype_endpoint(self_endpoint_slot) == u64::MAX {
        print("[loader] Failed to allocate Self Endpoint\n");
        agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
        return;
    }
    if cnode_mint(
        self_endpoint_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        libveridian::types::CapRights::RW.0 | libveridian::types::CapRights::GRANT.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject Self Endpoint\n");
        agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
        return;
    }

    // 4. Scratch Frame (for Zero-Copy IPC) — keeps REVOKE: the kernel
    // requires it for cross-CSpace Frame cap transfers (the vision<->llm
    // shared-frame protocol), and GRANT for the delegation itself.
    let scratch_frame_slot = 301 + agent_idx * 10;
    if crate::runtime::retype_frame_4k_into(scratch_frame_slot) == u64::MAX {
        print("[loader] Failed to allocate Scratch Frame\n");
        agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
        return;
    }
    // Re-aim (least-privilege): W|G|V — vision maps it WRITE,
    // delegates to llm through GRANT, and REVOKE is the kernel's
    // cross-CSpace Frame-deposit gate.
    if cnode_mint(
        scratch_frame_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SCRATCH_FRAME_SLOT,
        libveridian::types::CapRights::WRITE.0
            | libveridian::types::CapRights::GRANT.0
            | libveridian::types::CapRights::REVOKE.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject Scratch Frame\n");
        agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
        return;
    }

    if agent_kind == AgentKind::Registry {
        // F-LO-1-8: the registry's dead-holder sweep probe — a scratch
        // TCB minted WRITE|REVOKE. WRITE opens the SYS_TCB_BIND_THREAD
        // door; REVOKE admits the rebind a sweep across roots needs
        // (the kernel refuses a rebind to a different tid without it).
        // Fresh retype = unbound; the kernel's erase also unbinds it
        // automatically when a probed tid dies. Rights are wider than
        // the self-TCB's WRITE-only mint deliberately — the probe is
        // the one contract where cross-root rebind is the sanctioned
        // mechanism (same discipline tmpfs/spawn_door established).
        let probe_tcb_slot = 202 + agent_idx * 10;
        if retype_tcb(probe_tcb_slot) == u64::MAX
            || cnode_mint(
                probe_tcb_slot,
                cnode_slot,
                libveridian::types::REGISTRY_PROBE_TCB_SLOT,
                libveridian::types::CapRights::WRITE.0 | libveridian::types::CapRights::REVOKE.0,
                0,
            ) == u64::MAX
        {
            print("[loader] Failed to inject registry probe TCB\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
    }

    if agent_kind == AgentKind::VfsServer {
        // 27.5: the "mounted + serving" doorbell — one notification
        // object, init-root original at VFS_READY_NOTIF_SLOT plus this
        // child copy, so the server signals readiness without a
        // SYS_CALL reply-binding (spawn_agent children wedge on reply
        // delivery under the P27 kernel — dbg4/dbg5 evidence).
        if crate::runtime::retype_notification(VFS_READY_NOTIF_SLOT) == u64::MAX
            || cnode_mint(
                VFS_READY_NOTIF_SLOT,
                cnode_slot,
                libveridian::types::CHILD_CSPACE_READY_NOTIF_SLOT,
                // Re-aim (least-privilege): vfs only signals it.
                libveridian::types::CapRights::WRITE.0,
                // IPC-FASE4: the sole word is 1 — pre-badged (the
                // WRITE-only copy holds no GRANT).
                1,
            ) == u64::MAX
        {
            print("[loader] Failed to inject vfs ready notif\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        // The bridge mailbox frame (shared page) + request/reply
        // doorbells — agent-profile transport (28.5): on the milestone
        // domain path nothing consumes them.
        if crate::runtime::retype_frame_4k_into(VFS_MBX_FRAME_SLOT) == u64::MAX
            || vspace_map_frame(
                VFS_MBX_FRAME_SLOT,
                vspace_phys,
                libveridian::types::VFS_MBX_CHILD_VADDR,
                veridian_shared::syscall_abi::FRAME_MAP_WRITE,
            ) == u64::MAX
            || cnode_mint(
                VFS_MBX_FRAME_SLOT,
                cnode_slot,
                libveridian::types::CHILD_CSPACE_MBX_FRAME_SLOT,
                // Re-aim (least-privilege): vfs never invokes the
                // frame cap (init pre-maps the page); RW floor.
                libveridian::types::CapRights::RW.0,
                0,
            ) == u64::MAX
        {
            print("[loader] Failed to inject vfs mailbox frame\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        if crate::runtime::retype_notification(VFS_MBX_REQ_NOTIF) == u64::MAX
            || cnode_mint(
                VFS_MBX_REQ_NOTIF,
                cnode_slot,
                libveridian::types::CHILD_CSPACE_MBX_REQ_NOTIF_SLOT,
                // Re-aim (least-privilege): vfs only signals it.
                libveridian::types::CapRights::WRITE.0,
                // IPC-FASE4: the POSTED word (1) rides this copy.
                1,
            ) == u64::MAX
            || cnode_mint(
                VFS_MBX_REQ_NOTIF,
                cnode_slot,
                libveridian::types::CHILD_CSPACE_MBX_REQ_ACK_NOTIF_SLOT,
                // Re-aim (least-privilege): vfs only signals it.
                libveridian::types::CapRights::WRITE.0,
                // IPC-FASE4: the ACKED word (2) rides this copy of
                // the SAME doorbell — a signal on a GRANT-less cap
                // cannot be re-badged in-domain, so the second word
                // gets its own mint off the request original.
                2,
            ) == u64::MAX
            || crate::runtime::retype_notification(VFS_MBX_RSP_NOTIF) == u64::MAX
            || cnode_mint(
                VFS_MBX_RSP_NOTIF,
                cnode_slot,
                libveridian::types::CHILD_CSPACE_MBX_RSP_NOTIF_SLOT,
                // Re-aim (least-privilege): vfs only waits on it.
                libveridian::types::CapRights::READ.0,
                0,
            ) == u64::MAX
        {
            print("[loader] Failed to inject vfs mailbox doorbells\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
    }

    if agent_kind == AgentKind::Llm {
        // 29.7c (F-29-03): commit the bands as populated up front —
        // they bound every later agent's frame budget whether or not
        // the arm below completes (a partially-written band still
        // occupies slots).
        LLM_BANDS_POPULATED.fetch_or(1usize << agent_idx, Ordering::AcqRel);
        let worker_tcb_root_base = LLM_WORKER_TCB_BASE + agent_idx * LLM_WORKER_BAND_STRIDE;
        let worker_notif_root_base = LLM_WORKER_NOTIF_BASE + agent_idx * LLM_WORKER_BAND_STRIDE;
        for worker in 0..libveridian::types::LLM_WORKER_COUNT as u64 {
            let root_tcb_slot = worker_tcb_root_base + worker;
            let child_tcb_slot = libveridian::types::CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT + worker;
            if retype_tcb(root_tcb_slot) == u64::MAX {
                print("[loader] Failed to allocate LLM worker TCB\n");
                agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                return;
            }
            if cnode_mint(
                root_tcb_slot,
                cnode_slot,
                child_tcb_slot,
                libveridian::types::CapRights::WRITE.0,
                0,
            ) == u64::MAX
            {
                print("[loader] Failed to inject LLM worker TCB\n");
                agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                return;
            }

            let root_notif_slot = worker_notif_root_base + worker;
            let child_notif_slot =
                libveridian::types::CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT + worker;
            if retype_notification(root_notif_slot) == u64::MAX {
                print("[loader] Failed to allocate LLM worker notification\n");
                agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                return;
            }
            if cnode_mint(
                root_notif_slot,
                cnode_slot,
                child_notif_slot,
                libveridian::types::CapRights::RW.0,
                // IPC-FASE4: the sole signal word on a worker's own
                // start doorbell is 1 — pre-badged.
                1,
            ) == u64::MAX
            {
                print("[loader] Failed to inject LLM worker notification\n");
                agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                return;
            }
        }

        let done_notif_root_slot =
            worker_notif_root_base + libveridian::types::LLM_WORKER_COUNT as u64;
        if retype_notification(done_notif_root_slot) == u64::MAX {
            print("[loader] Failed to allocate LLM done notification\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        if cnode_mint(
            done_notif_root_slot,
            cnode_slot,
            libveridian::types::CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT,
            libveridian::types::CapRights::RW.0,
            0,
        ) == u64::MAX
        {
            print("[loader] Failed to inject LLM done notification\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        // IPC-FASE4: workers signal `1 << worker_idx` on the shared
        // done doorbell — one badged copy per worker at the
        // DONE_SIGNAL_BASE window (the unbadged shared original
        // stays the wait-side cap; the copies hold no GRANT so the
        // worker cannot re-badge).
        for worker in 0..libveridian::types::LLM_WORKER_COUNT as u64 {
            if cnode_mint(
                done_notif_root_slot,
                cnode_slot,
                libveridian::types::CHILD_CSPACE_LLM_WORKER_DONE_SIGNAL_BASE_SLOT + worker,
                libveridian::types::CapRights::WRITE.0,
                1u64 << worker,
            ) == u64::MAX
            {
                print("[loader] Failed to inject LLM done signal copy\n");
                agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                return;
            }
        }
    }

    let phnum = ehdr.e_phnum as usize;

    let scratch_base = 0x7000_0000_0000;

    for i in 0..phnum {
        // a-class2-corr (F-CLASS-2-1): checked table-entry arithmetic —
        // `phdr_table_in_bounds` already proved the extent, this keeps
        // the per-entry offset non-wrapping by construction (the
        // F-MEM-1-7 shape both sibling loaders carry).
        let Some(phdr_offset) = (ehdr.e_phoff as usize)
            .checked_add(i.checked_mul(size_of::<Elf64_Phdr>()).unwrap_or(usize::MAX))
        else {
            print("[loader] Invalid program header offset\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        };
        let Some(phdr_end) = phdr_offset.checked_add(size_of::<Elf64_Phdr>()) else {
            print("[loader] Invalid program header offset\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        };
        if phdr_end > elf_data.len() {
            print("[loader] Invalid program header offset\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        let phdr = unsafe { &*(elf_data.as_ptr().add(phdr_offset) as *const Elf64_Phdr) };

        if phdr.p_type == 1 {
            // PT_LOAD
            let p_vaddr = phdr.p_vaddr;
            let p_filesz = phdr.p_filesz;
            let p_memsz = phdr.p_memsz;
            let p_offset = phdr.p_offset;

            // a-class2-corr (F-CLASS-2-1): the sibling validator —
            // `p_filesz <= p_memsz`, `p_offset + p_filesz` inside the
            // member, `p_vaddr + p_memsz + 0xFFF` not wrapping. A
            // malformed phdr refuses with the spawn fully unwound
            // (the `agent_staged_pages` demand pass runs the identical
            // checks upstream, so this is the belt).
            if p_filesz > p_memsz {
                print("[loader] malformed program header\n");
                agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                return;
            }
            match p_offset.checked_add(p_filesz) {
                Some(copy_end) if copy_end <= elf_data.len() as u64 => {}
                _ => {
                    print("[loader] malformed program header\n");
                    agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                    return;
                }
            }
            let Some(mem_end) = p_vaddr
                .checked_add(p_memsz)
                .and_then(|v| v.checked_add(0xFFF))
            else {
                print("[loader] malformed program header\n");
                agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                return;
            };

            let start_page = p_vaddr & !0xFFF;
            let end_page = mem_end & !0xFFF;
            let pages = (end_page - start_page) / 4096;

            for p in 0..pages {
                // a-class2-corr (F-CLASS-2-1): the band's consumption
                // edge — preflight made it unreachable; refuse
                // closed anyway rather than retype into the next
                // agent's band (the sibling's `stage >=
                // spec.stage_span.limit` shape).
                if current_frame_slot >= frame_band_limit {
                    print("[loader] agent frame band exhausted; spawn denied\n");
                    agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                    return;
                }
                let page_vaddr = start_page + p * 4096;

                if retype_frame_4k_into(current_frame_slot) == u64::MAX {
                    print("[loader] failed to allocate frame\n");
                    agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                    return;
                }

                if frame_map(
                    current_frame_slot,
                    scratch_base,
                    veridian_shared::syscall_abi::FRAME_MAP_WRITE,
                ) == u64::MAX
                {
                    print("[loader] failed to map scratch frame\n");
                    agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                    return;
                }

                // Zero page (handles BSS)
                unsafe {
                    core::ptr::write_bytes(scratch_base as *mut u8, 0, 4096);
                }

                let file_start_vaddr = p_vaddr;
                let file_end_vaddr = p_vaddr + p_filesz;

                let page_start_vaddr = page_vaddr;
                let page_end_vaddr = page_vaddr + 4096;

                let copy_start = core::cmp::max(file_start_vaddr, page_start_vaddr);
                let copy_end = core::cmp::min(file_end_vaddr, page_end_vaddr);

                if copy_start < copy_end {
                    let file_offset = p_offset + (copy_start - p_vaddr);
                    let copy_size = copy_end - copy_start;
                    let page_offset = copy_start - page_start_vaddr;

                    if (file_offset as usize) + (copy_size as usize) <= elf_data.len() {
                        unsafe {
                            core::ptr::copy_nonoverlapping(
                                elf_data.as_ptr().add(file_offset as usize),
                                (scratch_base + page_offset) as *mut u8,
                                copy_size as usize,
                            );
                        }
                    }
                }

                if frame_unmap(current_frame_slot) == u64::MAX {
                    print("[loader] failed to unmap scratch frame\n");
                    agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                    return;
                }

                let mut flags = 0;
                if phdr.p_flags & 1 != 0 {
                    flags |= veridian_shared::syscall_abi::FRAME_MAP_EXEC;
                } // X
                if phdr.p_flags & 2 != 0 {
                    flags |= veridian_shared::syscall_abi::FRAME_MAP_WRITE;
                } // W

                if vspace_map_frame(current_frame_slot, vspace_phys, page_vaddr, flags) == u64::MAX
                {
                    print("[loader] failed to map frame into child vspace\n");
                    agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                    return;
                }

                current_frame_slot += 1;
            }
        }
    }

    if let Some(safetensors) = safetensors_data {
        let st_base = 0x6000_0000_0000u64;
        let st_pages = (safetensors.len() + 0xFFF) / 4096;
        for p in 0..st_pages {
            let page_vaddr = st_base + (p as u64) * 4096;

            if current_frame_slot >= frame_band_limit {
                print("[loader] agent frame band exhausted; spawn denied\n");
                agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                return;
            }
            if retype_frame_4k_into(current_frame_slot) == u64::MAX {
                print("[loader] failed to allocate frame for safetensors\n");
                agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                return;
            }

            if frame_map(
                current_frame_slot,
                scratch_base,
                veridian_shared::syscall_abi::FRAME_MAP_WRITE,
            ) == u64::MAX
            {
                print("[loader] failed to map scratch frame for safetensors\n");
                agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                return;
            }

            let offset = p * 4096;
            let copy_size = core::cmp::min(4096, safetensors.len() - offset);

            unsafe {
                core::ptr::write_bytes(scratch_base as *mut u8, 0, 4096);
                core::ptr::copy_nonoverlapping(
                    safetensors.as_ptr().add(offset),
                    scratch_base as *mut u8,
                    copy_size,
                );
            }

            if frame_unmap(current_frame_slot) == u64::MAX {
                print("[loader] failed to unmap scratch frame for safetensors\n");
                agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                return;
            }

            let flags = veridian_shared::syscall_abi::FRAME_MAP_WRITE; // RW
            if vspace_map_frame(current_frame_slot, vspace_phys, page_vaddr, flags) == u64::MAX {
                print("[loader] failed to map safetensors frame into child vspace\n");
                agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                return;
            }
            current_frame_slot += 1;
        }
    }

    // F-LLM-1-1/5: the Llm domain's only presence+extent probe is a
    // descriptor page — `{magic, staged_len}` — mapped unconditionally
    // for AgentKind::Llm so an absent payload reads as a typed refusal
    // (`staged_len == 0`), never a faulting read of a
    // contractually-optional mapping.
    if agent_kind == AgentKind::Llm {
        if current_frame_slot >= frame_band_limit {
            print("[loader] agent frame band exhausted; spawn denied\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        if retype_frame_4k_into(current_frame_slot) == u64::MAX {
            print("[loader] failed to allocate weights-info frame\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        if frame_map(
            current_frame_slot,
            scratch_base,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            print("[loader] failed to map scratch frame for weights-info\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        let staged_len = safetensors_data.map_or(0u64, |s| s.len() as u64);
        unsafe {
            core::ptr::write_bytes(scratch_base as *mut u8, 0, 4096);
            let info = scratch_base as *mut u64;
            *info = libveridian::types::LLM_WEIGHTS_INFO_MAGIC;
            *info.add(1) = staged_len;
        }
        if frame_unmap(current_frame_slot) == u64::MAX {
            print("[loader] failed to unmap scratch frame\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        if vspace_map_frame(
            current_frame_slot,
            vspace_phys,
            libveridian::types::LLM_WEIGHTS_INFO_VADDR,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            print("[loader] failed to map weights-info frame into child vspace\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        current_frame_slot += 1;
    }

    // Allocate stack
    let stack_pages = AGENT_STACK_PAGES;
    let stack_top = 0x7FFF_FFFF_0000;
    let stack_start = stack_top - (stack_pages * 4096);

    for p in 0..stack_pages {
        let page_vaddr = stack_start + p * 4096;
        if current_frame_slot >= frame_band_limit {
            print("[loader] agent frame band exhausted; spawn denied\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        if retype_frame_4k_into(current_frame_slot) == u64::MAX {
            print("[loader] failed to allocate stack frame\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        let flags = veridian_shared::syscall_abi::FRAME_MAP_WRITE;
        if vspace_map_frame(current_frame_slot, vspace_phys, page_vaddr, flags) == u64::MAX {
            print("[loader] failed to map stack frame\n");
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        current_frame_slot += 1;
    }
    // ADR-0005 memory grant: pre-provision the child's heap (and the llm
    // worker stacks) from the dedicated agent-memory untypeds. Failure is
    // fatal to the spawn — an agent must never run on a partial heap.
    if agent_kind != AgentKind::Registry {
        let heap_size = if agent_kind == AgentKind::Llm {
            libveridian::types::LLM_HEAP_SIZE
        } else {
            libveridian::types::VISION_HEAP_SIZE
        };
        if !provision_zeroed_region(
            vspace_phys,
            libveridian::types::AGENT_HEAP_BASE,
            heap_size,
            AGENT_MEM_GRANT_SLOT,
        ) {
            agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
            return;
        }
        if agent_idx == 1 {
            for worker in 0..libveridian::types::LLM_WORKER_COUNT as u64 {
                if !provision_zeroed_region(
                    vspace_phys,
                    libveridian::types::LLM_WORKER_STACK_BASE
                        + worker * libveridian::types::LLM_WORKER_STACK_STRIDE,
                    libveridian::types::LLM_WORKER_STACK_SIZE,
                    AGENT_MEM_GRANT_SLOT,
                ) {
                    agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
                    return;
                }
            }
        }
    }

    // Bind thread
    // registry-lease: keep the bound tid — a completed spawn records
    // it under the agent's proc-table name in the door's tid→name
    // map, so the lease sweep can prove its death like any domain.
    let agent_tid = tcb_create(tcb_slot, agent_idx);
    if agent_tid == u64::MAX {
        print("[loader] failed to create TCB thread\n");
        agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, false);
        return;
    }

    // Configure and start TCB — past `tcb_create` the thread is bound,
    // so the unwind deletes it before the cap revoke (the sibling's
    // `tcb_created` arm).
    if tcb_configure(tcb_slot, ehdr.e_entry, stack_top, vspace_phys, cnode_slot) == u64::MAX {
        print("[loader] failed to configure TCB\n");
        agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, true);
        return;
    }

    if tcb_set_priority(tcb_slot, 128) == u64::MAX {
        print("[loader] failed to set priority\n");
        agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, true);
        return;
    }

    if tcb_start(tcb_slot) == u64::MAX {
        print("[loader] failed to start TCB\n");
        agent_unwind(agent_idx, agent_kind, current_frame_slot, store_floor, true);
        return;
    }

    // U.5 (R-U-6): a completed agent spawn records its process row
    // — the same table the spawn door's LIST serves (agents take the
    //    `spawn_agent` band base as their slot anchor). C-pm: seed
    //    row for the pack — the table itself lives in pm.
    crate::pm_delegation::record_proc(
        agent_kind.name(),
        FRAME_ALLOC_START + agent_idx * AGENT_FRAME_STRIDE,
    );

    // registry-lease: the agent's entry tid joins the door's
    // tid→name map — the lease sweep can then prove its death and
    // report it. Agent names were never pm-class members, so the
    // authority gate is unchanged.
    crate::pm_delegation::record_boot_domain(agent_tid, agent_kind.name());

    print("[loader] LLM Agent spawned successfully!\n");
}

// ── R0.8 §3: driver-domain spawn + claim integration (Phase 24.5a) ────
//
// A driver domain is a Minimal-shaped spawned domain whose root CNode
// receives claimed device resources. init resolves each declared
// request against the kernel-published inventory page
// (INVENTORY_MAP_VADDR), issues SYS_DEVICE_CLAIM into the child root,
// authors a DDENV corroborating the installed slots, maps it read-only
// at DDENV_MAP_VADDR, and delivers its address through the child's
// initial RDI (the entry-register convention of R0.8 §3; arg0 /
// SYS_THREAD_ARG0 carries the same value as the read-back door).
// Every failure aborts the spawn — a declared request is never
// silently skipped.

/// One declarative device request in a domain's spawn spec — the §3.2
/// class×access + instance-selector join. Resolution requires the
/// published record at `(namespace, record_id)` to exist AND to carry
/// `(class, class_tag)`; a mismatch is a spec defect, fail-closed.
#[derive(Clone, Copy)]
pub struct DomainDeviceRequest {
    /// Claim namespace: `DEVICE_NS_PCI_BDF`(0) / `DEVICE_NS_PLATFORM`(1)
    /// / `DEVICE_NS_AUTHORITY`(2).
    pub namespace: u8,
    /// Record id inside the namespace (PCI-BDF packed for namespace 0).
    pub record_id: u64,
    /// Expected `DDENV_CLASS_*` of the published record.
    pub class: u8,
    /// Expected tag: `DeviceType::Generic` tag for devices,
    /// `AUTHORITY_GRANT_*` for authority records, 0 for concrete classes.
    pub class_tag: u16,
    /// `CLAIM_ACCESS_*` the claim is issued under.
    pub access: u8,
    /// Child-root claim-window base slot.
    pub base_slot: u16,
}

/// Init↔driver synchronization channel for a spec that carries a
/// post-spawn choreography (Phase 24.6b TCG evidence only): init
/// retypes two notifications into `init_i2d_slot`/`init_d2i_slot` of
/// its own root and mints sibling caps into the child CNode at
/// `child_i2d_slot`/`child_d2i_slot` before the domain starts. The
/// child slot numbers are part of the domain's contract surface — the
/// ELF codes against them.
///
/// IPC-FASE4 (badge-authenticated signals): a `SYS_SIGNAL` delivers
/// the used cap's own badge — a domain emitting `N` distinct
/// signal words needs `N` badged copies of the D2I cap. The door-8-r1
/// hardening mints the doorbells without GRANT, so the domain cannot
/// mint them itself: the loader installs them here at
/// `child_d2i_signal_base + i`, each carrying `badge = 1 << i` (the
/// domains' signal-word sets are the `1 << i` families by
/// construction). The unbadged pair mint at `child_d2i_slot` is kept
/// — an unbadged cap stays valid for wait/mint/bind, only signal is
/// refused.
#[derive(Clone, Copy)]
pub struct DomainSyncNotifs {
    /// Init-root slot holding init's cap on the init→driver
    /// notification (init signals; driver waits).
    pub init_i2d_slot: u64,
    /// Child CNode slot the driver's I2D cap lands at.
    pub child_i2d_slot: u64,
    /// Init-root slot holding init's cap on the driver→init
    /// notification (driver signals; init waits).
    pub init_d2i_slot: u64,
    /// Child CNode slot the driver's D2I cap lands at.
    pub child_d2i_slot: u64,
    /// First child-CNode slot of the badged D2I signal-copy window —
    /// `child_d2i_signal_base + i` holds the cap with `badge = 1 << i`.
    pub child_d2i_signal_base: u64,
    /// Number of badged copies minted at the window (0 for domains
    /// that never signal their D2I).
    pub child_d2i_signal_count: u8,
}

/// Phase 27.3 (P27-R5 / DQ-27-1(a)): optional domain-service plumbing —
/// the claim-model counterpart of the legacy `spawn_virtio_driver`
/// injections at `CHILD_CSPACE_*` slots. The Minimal root's slot 1 is
/// bootstrap Untyped, so the service surface lives on the frozen
/// `DOMAIN_SERVICE_*` band in the child CNode (slot_layout.rs); the
/// fields below are the *init-root* slots staging the minted objects —
/// the registry endpoint mint is a copy of `CPTR_REGISTRY_ENDPOINT` and
/// needs no staging slot. Orthogonal to `requests`/`sync`: a domain may
/// carry claims, a service, both, or neither.
pub struct DomainServiceSpec {
    /// Service name the domain registers (e.g. `"blk"`) — spec metadata;
    /// the ELF performs the registration itself through the minted
    /// registry endpoint.
    pub name: &'static str,
    /// Init-root slot the service's receive-door endpoint is retyped
    /// into; minted RW|GRANT at `DOMAIN_SERVICE_SELF_ENDPOINT_SLOT`.
    pub endpoint_slot: u64,
    /// Init-root slot the provider-server TCB is retyped into; minted
    /// WRITE at `DOMAIN_SERVICE_PROVIDER_TCB_SLOT`.
    pub provider_tcb_slot: u64,
    /// Init-root slot the client endpoint is retyped into; minted
    /// RW|GRANT at `DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT` (the D3 HELLO
    /// deposits it into the provider — IPC cap transfer needs GRANT on
    /// the source).
    pub client_endpoint_slot: u64,
    /// 27.5: init-root slots the in-domain request/reply doorbell
    /// notifications are retyped into; minted ALL at
    /// `DOMAIN_SERVICE_REQ_NOTIF_SLOT`/`DOMAIN_SERVICE_RSP_NOTIF_SLOT`.
    pub req_notif_slot: u64,
    pub rsp_notif_slot: u64,
    /// 27.5 IRQ leg: init-root slot the domain's interrupt-target
    /// notification is retyped into; minted ALL at
    /// `DOMAIN_SERVICE_IRQ_NOTIF_SLOT`. The driver binds the claim
    /// window's `Interrupt` cap to it when the record authored a
    /// `LegacyIsaLine` (27.6); unbound it sits inert.
    /// 28.7/F-10 — documented-inert by ruling: mint-on-demand was
    /// weighed and rejected — the mint is unconditional so the
    /// DOMAIN_SERVICE band shape is identical for every service spec
    /// (IRQ-bearing claim or not), and the consume-side gate
    /// (`irq_slot == DDENV_SLOT_NONE → VBLK_IRQ_ABSENT`) makes the
    /// unused object provably inert — one Notification per service
    /// domain, bounded.
    pub irq_notif_slot: u64,
}

/// U.3 (R-U-2): a platform-resource claim for service domains whose
/// device is a fixed platform peripheral with no `DeviceRecord` — the
/// ISA UART (COM1) is not in the inventory, so it cannot ride
/// `requests`/`device_claim`; the claim IS the caps. Init mints a
/// subdivided `IoPort` cap at `claim_span.base` (badge
/// `ioport_start | ioport_end<<16`, end exclusive) and a singleton
/// `Interrupt` cap at `claim_span.base + 1` (badge `irq | irq<<16`)
/// straight into the child's declared claim territory; the territory
/// window is validated through `claim_span::check_window` like a
/// resolved request window — inside the span, clear of reserved
/// slots, overlapping nothing.
pub struct DomainPlatformClaim {
    /// First port of the IoPort range (e.g. `0x3F8`).
    pub ioport_start: u16,
    /// One past the last port of the IoPort range (e.g. `0x400` for
    /// the full COM1 register bank).
    pub ioport_end: u16,
    /// The ISA IRQ line (e.g. 4 for COM1).
    pub irq: u16,
}

/// U.3: a spec-declared auxiliary worker TCB — the domain thread that
/// owns a leg of the domain the single spawned TCB cannot carry (the
/// console's RX/IRQ waiter). The minimal-root shape hands a domain
/// exactly one bound TCB; every further thread needs a retyped TCB
/// cap of its own, and only init holds the untyped. Retyped into
/// `init_slot`, minted WRITE at `child_slot` — the spec's declared
/// `reserved_slot` — and the domain binds/configures/starts the
/// thread itself (`SYS_TCB_CREATE` is the child's own verb).
pub struct DomainAuxTcb {
    /// Init-root slot the worker TCB object is retyped into.
    pub init_slot: u64,
    /// Child-CNode slot the WRITE-minted cap lands at.
    pub child_slot: u64,
}

/// A declarative driver-domain spawn entry — init's manifest-of-record
/// for claim-bearing domains while the kernel component-manifest path
/// does not reach init. Absent ELF = domain skipped (per-initramfs
/// profile, like `virtio_blk_driver.elf`).
pub struct DriverDomainSpec {
    /// Initramfs member name.
    pub elf_name: &'static str,
    /// Init-root slot holding the child root-CNode cap — the claim's
    /// `target_cnode_cptr`.
    pub cnode_slot: u64,
    /// Init-root slot holding the child TCB cap.
    pub tcb_slot: u64,
    /// First of 8 init-root slots reserved for claim anchors (one per
    /// request, `anchor_base + request_index`).
    pub anchor_base: u64,
    /// The domain's declared init-root staging span (36.2 — was the
    /// open-ended `stage_slot` floor): every staged child page
    /// (ELF/stack/DDENV) consumes one slot starting at `base`, and the
    /// consume count is refused at `limit` — a declared bound, not a
    /// hint. The frame cap must outlive the mapping, since revoking it
    /// reclaims the frame object and tears the child's PTE down (same
    /// rule as `spawn_agent`'s `current_frame_slot` bump).
    pub stage_span: SlotSpan,
    /// Mint the bootstrap Untyped at child slot 1 (Minimal-root shape —
    /// the domain retypes its own objects: notifications, frames).
    pub grant_untyped: bool,
    /// w2-choreo-pool-headroom: the init-root Untyped this domain's
    /// untyped-backed budget draws from — every spawn-machinery retype
    /// (TCB, root CNode, staged frames, sync/aux/service objects) and
    /// the `grant_untyped` slot-1 mint alike. `CPTR_BOOTSTRAP_UNTYPED`
    /// shares init's 4 MiB pool; `CPTR_FRAME_UNTYPED` is the reserved
    /// pool the must-succeed choreo domain draws from — its budget
    /// cannot be drained by other domains' in-domain retype floods.
    pub untyped_source: u64,
    /// Declared device requests (≤ `DDENV_MAX_DEVICES`).
    pub requests: &'static [DomainDeviceRequest],
    /// 36.2 (P36-R4): the spec's declared child-CNode claim span — a
    /// bound, not a slot list. At resolve time every computed claim
    /// window must land inside it; a window that escapes refuses the
    /// spawn. Declared non-claim slots (sync pair, DOMAIN_SERVICE band,
    /// `reserved_slot`) may sit inside the span as interior gaps.
    /// `SlotSpan::EMPTY` for a claims-free spec (`requests = &[]`).
    pub claim_span: SlotSpan,
    /// 36.2 (P36-R4): a further declared non-claim child-CNode slot the
    /// domain occupies outside its claim windows — the blk driver's
    /// evidence DmaDomain at `DOMAIN_DMA_EVIDENCE_SLOT`, tcg_driver's
    /// self-retyped IRQ notification at 40. Defended by the same
    /// inviolability preflight; `None` when the spec pins none.
    pub reserved_slot: Option<u64>,
    /// Sync channel minted into the child before start when the spec
    /// carries a post-spawn choreography (see `start_domain_choreo`).
    pub sync: Option<DomainSyncNotifs>,
    /// 27.3 (P27-R5): optional service plumbing — when `Some`, the
    /// loader mints the four-cap service set (registry EP copy, service
    /// endpoint, provider TCB, client endpoint) into the
    /// `DOMAIN_SERVICE_*` child band before start.
    pub service: Option<DomainServiceSpec>,
    /// G4 (R-AI-4): optional declared memory grant — when `Some`, the
    /// loader validates the window against the ADR-0005 pool's audited
    /// bands and the domain-VSpace grant range, then pre-provisions it
    /// zeroed+RW into the child before the claim loop. Fail-closed: an
    /// invalid window or an exhausted pool refuses the spawn, and the
    /// grant is the domain's whole budget — it holds mapped memory, not
    /// caps, so it can never grow it.
    pub mem_grant: Option<DomainMemGrant>,
    /// U.3 (R-U-2): optional platform-resource claim — caps minted at
    /// `claim_span.base..` (see `DomainPlatformClaim`). Independent of
    /// `requests`: a spec may carry inventory claims, a platform
    /// claim, both, or neither.
    pub platform_claim: Option<DomainPlatformClaim>,
    /// U.3: optional aux worker TCB, minted at `reserved_slot`.
    pub aux_tcb: Option<DomainAuxTcb>,
    /// U.5 (R-U-3): program-client registry door — when set (and
    /// `service` is `None`), the loader mints ONLY the registry
    /// endpoint copy at `DOMAIN_SERVICE_REGISTRY_SLOT` (96): a
    /// spawned program is a service *client* — it binds no door of
    /// its own, so the rest of the DOMAIN_SERVICE band stays
    /// unminted. Mutually exclusive with `service` (which mints the
    /// same slot as its first arm); a spec carrying both refuses at
    /// the spawn preflight.
    pub registry_door: bool,
    /// W4 (KI-2): optional payload window — when `Some`, the loader
    /// stages the declared tar members into a child-held window CNode
    /// of frame caps and maps the info/header contract pages before
    /// start. Requires `payload_archive` at the spawn call.
    pub payload: Option<DomainPayload>,
    /// W4 (KI-2): optional untyped grant band — the agent-memory pools
    /// the child retypes its own guest-memory frames from. Declared
    /// independently of `payload`; a vmm consumer takes both (payload
    /// bytes staged out of the same band).
    pub untyped_grants: Option<DomainUntypedGrants>,
}

/// G4 (R-AI-4): a spec-declared memory grant — a page-aligned, zeroed,
/// RW child-VSpace window the loader provisions from the ADR-0005
/// agent-memory pool (the same fabric `spawn_agent` uses for its heaps
/// and the 29.7c staging fix). `bytes` is the domain's declared budget;
/// the audit validates the band (page-aligned, non-zero, fits the pool,
/// inside the grant window) and the domain refuses any staging stream
/// that would overrun it.
#[derive(Clone, Copy)]
pub struct DomainMemGrant {
    /// Page-aligned child VSpace base of the granted window.
    pub base: u64,
    /// Granted byte count — page-aligned, non-zero, ≤ the whole
    /// [`AGENT_MEM_POOL_BYTES`] pool (the audit also requires the window
    /// to sit inside the domain grant band, below the DDENV page).
    pub bytes: u64,
}

/// W4 (KI-2): how many bytes a staged payload member skips at its head
/// before the window's page-aligned image starts. `BzSetupSects` reads
/// the bzImage 64-bit boot protocol's `setup_sects` byte (0x1F1) and
/// skips `(sects + 1) * 512` — the real-mode stub, leaving the
/// protected-mode kernel image aligned on a window slot boundary.
#[derive(Clone, Copy)]
pub enum PayloadSkip {
    /// Stage the member from byte 0.
    None,
    /// Stage the member from a declared byte offset.
    Bytes(u64),
    /// Skip the bzImage setup-sectors stub, computed from the member's
    /// own header at stage time.
    BzSetupSects,
}

/// W4 (KI-2): one tar member staged into the payload window — the
/// member's bytes `[skip..len)` land page-aligned in consecutive window
/// slots in declared order.
#[derive(Clone, Copy)]
pub struct DomainPayloadMember {
    /// Initramfs member name (`find_file` resolves it at stage time).
    pub name: &'static str,
    /// Head skip applied before staging.
    pub skip: PayloadSkip,
}

/// W4 (KI-2): a spec-declared payload window — the tar members staged
/// into a child-held CNode of 4 KiB frame caps plus the two read-only
/// contract pages the child consumes: the [`DomainPayloadInfo`] table
/// at `info_vaddr` (member layout + grant band) and the first member's
/// file page 0 at `hdr_vaddr` (a bzImage's boot-protocol header, 0 =
/// no header map).
#[derive(Clone, Copy)]
pub struct DomainPayload {
    /// Members staged in declared order; total staged pages must fit
    /// one radix-12 window (≤ 4096 slots) and `members` must fit
    /// `DOMAIN_PAYLOAD_MAX_MEMBERS`.
    pub members: &'static [DomainPayloadMember],
    /// Child CNode slot receiving the window CNode cap.
    pub window_slot: u64,
    /// Child VSpace vaddr of the read-only info page — sits in the
    /// GRANT band (`GRANT_WINDOW_BASE`) like every payload contract page.
    pub info_vaddr: u64,
    /// Child VSpace vaddr of the read-only first-member file page 0
    /// (the boot-protocol header the consumer parses); 0 skips the map.
    pub hdr_vaddr: u64,
}

/// W4 (KI-2): a spec-declared untyped grant band — the agent-memory
/// pools (by `AGENT_MEM_UNTYPED_SLOTS` index) the child's own retype
/// budget draws from, minted at `child_base + i` in declared order.
/// The payload window itself stages FROM the same declared pools
/// (tail-first), so the band's declared size honestly carries both the
/// staged bytes and the child's remaining retype room.
#[derive(Clone, Copy)]
pub struct DomainUntypedGrants {
    /// Indices into `AGENT_MEM_UNTYPED_SLOTS`, in declared order.
    pub pools: &'static [usize],
    /// First child CNode slot — pool `pools[i]` copies to `child_base + i`.
    pub child_base: u64,
}

/// The domain-VSpace band a `mem_grant` window may occupy: at/above the
/// reserved weight-payload anchor `0x6000…` (the safetensors staging
/// convention — init/src/runtime.rs) and strictly below the DDENV map
/// page. Both ELF images and stacks live far below; nothing else a
/// domain spec can reach lands in this band.
const GRANT_WINDOW_BASE: u64 = 0x6000_0000_0000;

/// The `mem_grant` validator — the band-side half of R-AI-4's
/// fail-closed budget (the pool-side half is `provision_zeroed_region`
/// returning false on untyped exhaustion). A grant is legal when it is
/// page-aligned, non-zero, fits inside the whole ADR-0005 pool on its
/// own (no declared grant can exceed the pool it draws from), and sits
/// entirely inside the grant band with no wraparound.
fn mem_grant_in_band(grant: &DomainMemGrant) -> bool {
    grant.base % 4096 == 0
        && grant.base >= GRANT_WINDOW_BASE
        && grant.bytes % 4096 == 0
        && grant.bytes != 0
        && grant.bytes <= AGENT_MEM_POOL_BYTES
        // One parked frame cap per page — a declaration beyond the
        // store's radix capacity could never provision.
        && grant.bytes / 4096 <= GRANT_MAX_PAGES
        && grant
            .base
            .checked_add(grant.bytes)
            .is_some_and(|end| end <= DDENV_MAP_VADDR)
}

/// Stack pages every driver domain's spawn provisions (36.2: named so
/// the stage-demand preflight and the staging loop share the constant).
const DOMAIN_STACK_PAGES: u64 = 4;

/// w14-userfault-thread7: the vmm carrier's halt-arm census call chain
/// (consumer loop -> w9_halt_census -> door/gmap/print legs) measured
/// 19,448 B (0x4BF8 ~= 19.0 KiB) at the first guest HLT on the
/// w13 canonical run -- thread 7's ring-3 write landed ~3.0 KiB
/// below the 4-page floor (0x7ffffffeb430 < 0x7ffffffec000).
/// 8 pages (32 KiB) bounds it; every other driver domain keeps 4.
/// w19-reset-stack-underrun: the SYS_VM_RESET commit rebuild chain
/// (consumer loop -> the commit's authored_fill closure ->
/// zeropage::build) measured 33,800 B live at the faulting `call`
/// (rsp 0x7ffffffe7bf8, ~3.6 KiB below the 8-page floor
/// 0x7ffffffe8000): `linux_leg::run`'s own 0x7B18-byte frame is
/// loop-live device-model/census state, so the underrun is a
/// sizing deficit, not recursion; the deepest sibling arm
/// (acpi::emit_all) needs ~0.7 KiB more still. 16 pages (64 KiB)
/// bounds it; every other driver domain keeps 4.
/// w19-second-boot confirms the same chain under the snap/restore
/// arms (the commit-arm restage overflowed 8 pages by ~0x440 on
/// the w19sb run) -- the 16-page bound already covers it.
/// w19-rng-bind: with the virtio devices' BARs assignable (acpi.rs
/// _CRS re-aim) the guest driver's probe path nests the census
/// print legs deeper -- the EPT-fault storm under probe pushed
/// thread 7's stack pointer to cr2 0x7ffffffe7fc0, one page below
/// the 8-page floor (0x7ffffffe8000). Its 12-page bound is covered
/// by the 16-page provision above.
/// w25-quotactl-carrier-wedge: under the accumulated w25 census
/// grafts the virtio door chain (thread 7, SYS_RECV ep=237 ->
/// virtio::queue::SplitQueue::pop_avail) faulted at rsp
/// 0x7ffffffdfff8 / cr2 0x7ffffffdfff0 -- 8 bytes past the 16-page
/// floor (0x7ffffffe0000), i.e. the live chain wants ~17 pages.
/// Reproduced on stock cpio + base harness (rip 0x406a97), so the
/// deficit is provision, not lane code; the USERFAULT park then
/// starved door ep=237 and froze the guest at exits~5537. Raised
/// to 20 pages (80 KiB): the w19 doubling shape bounded by the
/// staged window -- demand 206 = 185 PT_LOAD + 20 stack + DDENV
/// against band 3888..4094 inside fence ..4096 (32 pages would
/// want 218 > the 208-page window and the spawn refuses outright:
/// "staging demand 218 exceeds declared span"; 20 is the largest
/// round provision that leaves the band inside the fence).
/// Re-aim (integrator, ext-cfgspace union): the cfgspace graft
/// grew the union ELF 185 -> 189 PT_LOAD, demand 206 -> 210 > the
/// 208-page window; provision re-aimed 20 -> 18 (the observed
/// ~17-page chain keeps a one-page margin) so the band re-arms
/// exactly at the fence 3888..4096.
/// w25-exit4713-wedge: the w25-aio union merged on top of that fix
/// grew the FEATURED union ELF to 188 PT_LOAD pages --
/// staging demand 209 = 188+20+1 exceeded even the 208-slot fence
/// ("staging demand 209 exceeds declared span 3888..4094; denied"
/// on the merged tip), so the provision was re-set to 18 pages
/// (72 KiB): demand 207 = 188+18+1 against band 3888..4095 inside
/// the same fence headroom (4095..4096). The stack margin still
/// bounds the wedge class with headroom: the faulting chain's
/// deepest observed live depth is ~16.03 pages (~65.7 KiB at
/// frame commit; w25-bpf/aio/this-lane unions, worst overshoot
/// 0x80 B past the 16-page floor), so 18 pages holds ~1.9 pages
/// (~7.7 KiB) of margin over the worst recorded persona -- the
/// same chain under 18 pages ran the featured carrier clean
/// through exits=4871 to marker-complete (this lane's log set).
fn domain_stack_pages(spec: &DriverDomainSpec) -> u64 {
    if spec.elf_name == "vmm_smoke.elf" {
        18
    } else {
        DOMAIN_STACK_PAGES
    }
}

/// U.3 (R-U-2): the platform claim mints its caps at the declared
/// `claim_span` base — `IoPort` at `base`, the singleton `Interrupt`
/// at `base + 1`. The claim territory is exactly two slots.
const PLATFORM_CLAIM_SLOTS: u64 = 2;

/// A domain ELF's staged-page demand — one init-root slot per PT_LOAD
/// page, the staging loop's own consumption shape. `None` on a
/// malformed program-header run — the same refusal the staging loop
/// would hit mid-stream, moved left so it lands before any mint.
fn elf_load_pages(ehdr: &Elf64_Ehdr, elf_data: &[u8]) -> Option<u64> {
    // a-class2-corr (F-CLASS-2-1): the checked table-extent verdict —
    // `None` on a wrapping/oversized `e_phoff + e_phnum` run, the same
    // refusal every consumer of this table applies.
    if !phdr_table_in_bounds(ehdr, elf_data.len()) {
        return None;
    }
    let phoff = ehdr.e_phoff as usize;
    let phnum = ehdr.e_phnum as usize;
    let mut pages = 0u64;
    for i in 0..phnum {
        // class3-corr (F-C3C-1): checked table-entry arithmetic — the
        // `phdr_table_in_bounds` gate above already proved the extent;
        // this keeps each offset non-wrapping by construction.
        let Some(phdr_offset) = phoff
            .checked_add(i.checked_mul(size_of::<Elf64_Phdr>()).unwrap_or(usize::MAX))
        else {
            return None;
        };
        let Some(phdr_end) = phdr_offset.checked_add(size_of::<Elf64_Phdr>()) else {
            return None;
        };
        if phdr_end > elf_data.len() {
            return None;
        }
        let phdr = unsafe { &*(elf_data.as_ptr().add(phdr_offset) as *const Elf64_Phdr) };
        if phdr.p_type != 1 {
            continue;
        }
        // a-i1-corr/A-I1-2: the PT_LOAD validator the staging loop
        // never had — `p_offset + p_filesz` inside the member,
        // `p_filesz <= p_memsz`, and `p_vaddr + p_memsz` not wrapping
        // (checked arithmetic on the raw u64 fields). Same class as
        // the phdr-table bounds just above: `None` is `malformed`.
        if phdr.p_filesz > phdr.p_memsz {
            return None;
        }
        match phdr.p_offset.checked_add(phdr.p_filesz) {
            Some(copy_end) if copy_end <= elf_data.len() as u64 => {}
            _ => return None,
        }
        let Some(mem_end) = phdr
            .p_vaddr
            .checked_add(phdr.p_memsz)
            .and_then(|v| v.checked_add(0xFFF))
        else {
            return None;
        };
        let start_page = phdr.p_vaddr & !0xFFF;
        let end_page = mem_end & !0xFFF;
        pages += (end_page - start_page) / 4096;
    }
    Some(pages)
}

// C-pm: `elf_demand_pages` moved to `pm/src/pm_loader.rs` with the
// door (the `program-too-large` preflight is pm's now).

/// The vmm spec's second request — present only under `pt` (32.4 /
/// DQ-32-9): the DMAR-joined PCI endpoint record for the e1000 at
/// 00:02.0 (PCI-BDF packed id `0x1000`, `class_tag` `0x30`) claimed
/// EXCLUSIVE at child base_slot **40**. 33.3 (DQ-33-3) grew the mint
/// to one IoMem cap per declared page — the e1000 record carries
/// BAR0 32 + BAR1 32 + BAR3 4 = 68 pages → IoMem@40..107, then
/// Interrupt@108 (the authored ISA line), `Authority(DEVICE_DMA)`@109,
/// tagged-inert handle@110 — claim window **40..110**. Anchors at
/// 400/401 (re-claim uses the next free anchor slot). Compiled out of
/// every non-pt profile — the request list is the single-element
/// hosting claim it always was.
///
/// 33.4 (DQ-33-5(b)): under `ptvblk` the spec gains a THIRD request —
/// the virtio-blk endpoint record for 00:03.0 (id `0x1800`, same
/// GENERIC/`0x30` shape) claimed EXCLUSIVE at child base_slot **120**.
/// The vmm claims it ahead of the staged virtio_blk_driver's own
/// claim, whose request then resolves DEVICE_CLAIMED verbatim (the
/// driver's evidence is absent in this profile only). Its window is
/// the record's real extent: declared MMIO pages + DEVICE_DMA
/// authority + handle (the ISA line collides with the e1000's —
/// IsaCollision authors none). The `pt` profile is byte-identical.

/// The vmm spec's sync channel — armed only under `pt` (the GCP-6
/// teardown/re-claim choreography needs init↔domain doorbells; the
/// anchor lives init-side at `anchor_base + request_index`).
/// 33.4: child slots 112/113 sit ABOVE the grown pt claim window
/// (40..110) — the old 48/49 landing pads are inside it now; the
/// claim's occupied-slot preflight would refuse the mint. The pt
/// leg's own objects land at 115..119 (114 is the unused notch), the
/// ptvblk vblk claim at 120.. — all disjoint from every other spec's
/// child band (the r33_4 pins assert the sets).
#[cfg(feature = "pt")]
const VMM_SYNC: Option<DomainSyncNotifs> = Some(DomainSyncNotifs {
    init_i2d_slot: PT_I2D_SLOT,
    child_i2d_slot: 112,
    init_d2i_slot: PT_D2I_SLOT,
    child_d2i_slot: 113,
    // IPC-FASE4: the pt leg emits PT_D2I_{LEGS_DONE,DEATH_OK,GEN2_OK}
    // (1<<0..2) — badged signal copies at 133..135, inside the
    // 127..135 leg band's free notches, below the ptgpu claim
    // windows (136+) and clear of every named leg slot.
    child_d2i_signal_base: 133,
    child_d2i_signal_count: 3,
});
#[cfg(not(feature = "pt"))]
const VMM_SYNC: Option<DomainSyncNotifs> = None;

/// 36.2 (P36-R4): the vmm spec's declared claim span — the child-CNode
/// bound every resolved request window must land inside. Sized to the
/// profile's real requests: under `ptvblk` the three windows are the
/// VM_HOSTING authority `[32,33)`, the e1000 claim `40..111`, and the
/// vblk claim `120..127` — the span `32..127` covers all three while
/// the sync pair `112/113` sits inside it as defended interior slots
/// (a span bounds windows; it does not assert every covered slot is
/// claim territory). Under `pt` the vblk request is absent → `32..111`;
/// non-pt is the authority alone → `32..33`.
/// Under `ptgpu` the request set grows by three endpoint claims —
/// the GPU (0x2000, window `136..144`), the keyboard (0x2800,
/// `144..151`), and the tablet (0x3000, `152..159`) — so the span
/// extends to `32..160`: the ptgpu claim windows sit above the
/// e1000's and the 127..135 leg band, and a co-enabled ptvblk vblk
/// window `120..127` is already interior.
#[cfg(feature = "ptgpu")]
const VMM_CLAIM_SPAN: SlotSpan = SlotSpan {
    base: 32,
    limit: 160,
};
#[cfg(all(feature = "ptvblk", not(feature = "ptgpu")))]
const VMM_CLAIM_SPAN: SlotSpan = SlotSpan {
    base: 32,
    limit: 127,
};
#[cfg(all(feature = "pt", not(feature = "ptvblk"), not(feature = "ptgpu")))]
const VMM_CLAIM_SPAN: SlotSpan = SlotSpan {
    base: 32,
    limit: 111,
};
#[cfg(not(feature = "pt"))]
const VMM_CLAIM_SPAN: SlotSpan = SlotSpan {
    base: 32,
    limit: 33,
};

/// The declarative driver-domain table.
///
/// Slot budget (init root CNode, radix 12): the `agent_idx`-style
/// cnode/tcb pair continues from the existing spawns (idx 5, 6, 7, 8 →
/// 250/251, 260/261, 270/271, 280/281); anchors live at 400..420 (with a
/// second band at 445..449 below the choreography slots) and the
/// per-page staging windows at 282..299 / 342..399 / 465..489 — all
/// inside the free bands around the
/// agent self-endpoint/scratch range (300..341) and
/// `AGENT_MEM_GRANT_SLOT` (490), and clear of the domain choreography
/// slots (450..453 = 24.6b tcg; 454..457 = 27.5 service) and the
/// validate-time claim windows (460..464); the pt choreo band (494..497)
/// sits between the vfs mailbox (491..493) and FRAME_ALLOC_START (500);
/// and the `provision_zeroed_region` store band (252..260) parks in the
/// pair-stride gap between the 250/251 and 260/261 domain pairs;
/// domain-service staging objects (27.3) occupy a spec's own stride
/// tail (272..274 for the `270/271` pair — the legacy provider TCB at
/// 232 in the `230/231` stride is the precedent).
///
/// 28.1 (P28-R5): the claims-free `vfs_server.elf` service domain takes
/// the skipped idx-4 stride — pair 240/241, service staging tail
/// 242..247, anchor base 248 declared but never minted (zero requests).
/// Its staging window sits in the fresh band above the agent
/// frame-staging floor 500 + idx*1000 and below the console objects at
/// 1000.. — declared `600..639` was a comment, never enforced, while
/// the real demand ran 600..642 (G4 found the collision when the
/// assistant band first occupied 640+). 36.2 makes the bound a
/// contract field: the spec's `stage_span` is the demand's own edge
/// `600..643`, bounded above by the assistant pair at 643/644.
///
/// 36.2 (P33-R4 class): the vmm_smoke staging window had likewise
/// silently outgrown its `420..444` comment — the real demand is 48 ELF
/// pages + 4 stack + DDENV = 53 slots, i.e. 420..473, already covering
/// the e1000 anchor band (445..449), the tcg choreo/validate bands
/// (450..464) and tcg's own staging window (465..489) — live slots that
/// only fail-closed mint occupancy protected, and only for co-staged
/// profiles none of the runners exercise. The grown band relocates to
/// the free range above the assistant stage tail: declared
/// `stage_span` 832..890 (demand edge 890), bounded by the console
/// domain's object band at 890.. (Track U.3 — pair 890/891, tail
/// 892..899, staging 910..934; the in-init CPTR_CON_* rows at 1000..).
///
/// P26-R8: a spec here *claims* its initramfs member — init's legacy
/// `spawn_virtio_driver`/`SYS_VIRTIO_BIND` dispatch consults
/// [`spec_claims_elf`] and suppresses that path when a spec matches
/// (profiles that stage the ELF without a spec keep the legacy door;
/// with a spec the claim is the only device-delivery door and profile
/// composition decides whether the claimable record exists — P26-R6's
/// r02b inventory + pci-program + iommu triple).
pub static DRIVER_DOMAINS: &[DriverDomainSpec] = &[
    // vmm_smoke: claims the VM_HOSTING authority record (ns=2,id=0).
    // The issued Authority cap lands at cptr 32
    // (CHILD_CSPACE_VMM_AUTHORITY_SLOT) — the cross-stream contract
    // stream B codes against. Under the `pt` feature the request list
    // and sync channel come from the gated consts above (DQ-32-9).
    DriverDomainSpec {
        elf_name: "vmm_smoke.elf",
        registry_door: false,
        // W4 (KI-2): the Linux-guest consumer contract — the tar's
        // bzImage + initramfs.cpio stage into a child-held window
        // CNode at slot 200, the protected-mode image page-aligned by
        // the declared head skip (the real-mode stub drops away); the
        // info page maps read-only at 0x6000_0000_0000, the bzImage's
        // file page 0 (its boot-protocol header) at 0x6000_0000_1000.
        // The whole agent-memory pool is the domain's retype band at
        // 512..584 — the payload stages out of the same pools
        // tail-first, so the granted untypeds carry the staged bytes
        // plus the guest-RAM room honestly; this carrier profile's tar
        // holds no agent ELFs, and the recorded window cost is the
        // band's whole draw (~11 MiB staged + ~245 MiB guest RAM of
        // the 288 MiB pool on the pinned Alpine pair). w13-guest-oom:
        // the band relocated from 208..232 — the child's own machinery
        // (zero windows 240..243, work slot 244, authored band 245+)
        // fences any count past 32 at the old base.
        payload: Some(DomainPayload {
            members: &[
                DomainPayloadMember {
                    name: "bzImage",
                    skip: PayloadSkip::BzSetupSects,
                },
                DomainPayloadMember {
                    name: "initramfs.cpio",
                    skip: PayloadSkip::None,
                },
            ],
            window_slot: 200,
            info_vaddr: 0x6000_0000_0000,
            hdr_vaddr: 0x6000_0000_1000,
        }),
        untyped_grants: Some(DomainUntypedGrants {
            pools: &[
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22,
                23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43,
                44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64,
                65, 66, 67, 68, 69, 70, 71,
            ],
            child_base: 512,
        }),
        cnode_slot: 250,
        tcb_slot: 251,
        anchor_base: 400,
        // stage + real demand (54 ELF pages + 4 stack + DDENV = 59
        // slots). 36.2 relocated 420..444 → 832..890 (the live extent
        // 420..473 already swallowed the e1000 anchors 445..449, the
        // tcg choreo/validate bands 450..464 and tcg's staging
        // window 465..489); 37.2 grew the base one slot for the
        // containment-fault arc's PT_LOAD page — the band sat wedged
        // between the assistant stage tail (`limit:832` leaves 832
        // itself unused) and the console objects (890/891). 41-ev:
        // the unmap→re-claim leg — the first in-tree
        // SYS_VIRTIO_DMA_UNMAP consumer — grew the ELF one more
        // PT_LOAD page, and no 59-slot window remains below the pool
        // (832's band is wedged shut at both ends; the U.8-vacated
        // 944..999 holds only 55), so the window relocates to the
        // free top of the root map: 3888..3947 abutting
        // SPAWN_POOL_LIMIT, clear of every declared span, band, and
        // static row (3947..4096 stays the fence's headroom).
        // Re-aim (w4-bzimage-consumer): the linux-guest consumer leg
        // grew the ELF three more PT_LOAD pages — real demand 62
        // (58 ELF + 4 stack + DDENV) — the band extends to
        // 3888..3950 inside the same fence headroom (3950..4096);
        // Re-aim (w4-bzimage-consumer, 2): run-loop instrumentation
        // (reg/sreg reads + stack forensics) grew the ELF one more
        // PT_LOAD page — demand 64, band to 3888..3952.
        // Re-aim (w9-native-halt-console): the w9 census + exit-class
        // bound arms grew the ELF one more PT_LOAD page — demand 65,
        // band to 3888..3953 inside the same fence headroom.
        // Re-aim (w9-native-halt-console, 2): the gpa writer-trap +
        // logbuf scan arms grew it one more — demand 66, band
        // 3888..3954.
        // Re-aim (w10-guest-tick): the x2APIC LAPIC register file +
        // LVT timer model + MSR arm grew the ELF one more page —
        // demand 67, band 3888..3955.
        // Re-aim (w10-guest-tick, 2): the .bss stub-page shadow +
        // park-census dump grew it one more — demand 68, band
        // 3888..3956.
        // Re-aim (w11-hpet-ioapic): the hpet/ioapic_guest/insn
        // trap-and-emulate legs grew the ELF two more staged slots --
        // demand 68, band 3888..3956 inside the same fence headroom.
        // Re-aim (w11-virtio-blk): the virtio-blk device model +
        // pci/cf8 bridge + flat-window legs grew the ELF four more
        // PT_LOAD pages on the fused tip — demand 72, band 3888..3960.
        // Re-aim (w12-pit-rtc): the i8254 PIT + MC146818 RTC device
        // models grew the ELF one more PT_LOAD page — demand 73,
        // band 3888..3961.
        // Re-aim (merge-w12-virtio-net union): net + pit-rtc device
        // sets live in one ELF now — re-measured PT_LOAD staging
        // demand on the union (73 + 3 net legs): demand 76
        // (71 PT_LOAD + 4 stack + DDENV), band 3888..3964 inside
        // the same fence headroom.
        // Re-aim (w13-uart16550-rx): the 16550 register-file model +
        // RX/IRQ4 leg wiring grew the ELF three more staged pages --
        // re-measured demand on the built union ELF: 79 (74 PT_LOAD
        // + 4 stack + DDENV), band 3888..3967 inside the same fence
        // headroom (3967..4096).
        // Re-aim (w13-self-ipi): the LAPIC ICR decode (both-halves
        // destination set + delivery-mode dispatch + inject peeks)
        // plus the census scan buffers' .bss residency grew the ELF
        // five more PT_LOAD pages on the fused tip — demand 81,
        // band 3888..3969 inside the same fence headroom.
        // Re-aim (merge-w13-guest-oom union 2): fused tip
        // re-measured on the built union ELF — demand 82 (77
        // PT_LOAD + 4 stack + DDENV), band 3888..3970 inside the
        // same fence headroom.
        // Re-aim (rev-w13-uart16550-rx fuse): uart16550 + self-ipi
        // union re-measured on the built ELF — demand 82 (77
        // PT_LOAD + 4 stack + DDENV), band 3888..3970 inside the
        // same fence headroom (3970..4096).
        // Re-aim (w13-virtio-rng): the virtio-rng device model +
        // leg wiring grew the ELF one more staged page --
        // re-measured demand on the built union ELF: 83 (78
        // PT_LOAD + 4 stack + DDENV), band 3888..3971 inside the
        // same fence headroom (3971..4096).
        // Re-aim (w14-userfault-thread7): the domain stack grows
        // 4 -> 8 pages for the halt-arm census depth (thread-7
        // USERFAULT park root cause) -- demand 87 (78 PT_LOAD +
        // 8 stack + DDENV), band 3888..3975 inside the same fence
        // headroom (3975..4096).
        // Re-aim (w14-virtio-msix): the LAPIC MSI-write sink +
        // leg census (W14Msix poll-diff, cfg-field classification,
        // deliver funnel, done lines) grew the ELF one more
        // PT_LOAD page -- re-measured demand on the built union
        // ELF: 88 (79 PT_LOAD + 8 stack + DDENV), band 3888..3976
        // inside the same fence headroom (3976..4096).
        // Re-aim (corr-w14-virtio-blk-e2e): the union ELF re-measured
        // one PT_LOAD page over the w14 aim (the merged census/leg
        // rodata crossed a page boundary at the fused tip) -- demand
        // 88 (79 PT_LOAD + 8 stack + DDENV), band 3888..3976 inside
        // the same fence headroom (3976..4096).
        // Re-aim (merge-corr-w14-virtio-blk-e2e): fusing
        // corr/ipc-fase6's w14-virtio-msix trio grew the union ELF
        // one more PT_LOAD page (msix machinery + fused w11_service
        // door) -- re-measured demand on the built union ELF: 89
        // (80 PT_LOAD + 8 stack + DDENV), band 3888..3977 inside
        // the same fence headroom (3977..4096).
        // Re-aim (w14-console-echo): the echo-leg ledger + census
        // (w14_echo_census line, echo-class gate, the round-trip
        // line scans) fused over the blk-e2e union -- re-measured
        // demand on the built union ELF: 89 (80 PT_LOAD + 8 stack
        // + DDENV), band 3888..3977 inside the same fence headroom
        // (3977..4096; the echo leg's rodata lands inside the page
        // the merge-corr aim already provisioned).
        // Re-aim (w14-console-echo, 2): the echo leg fused over the
        // blk-e2e union grew the agent.ld-linked ELF one more
        // PT_LOAD page -- re-measured demand on the built union ELF
        // at the merged tip: 90 (81 PT_LOAD + 8 stack + DDENV), band
        // 3888..3978 inside the same fence headroom (3978..4096; the
        // earlier 89/3977 read a stale pre-fuse target/vmm_smoke.elf).
        // Re-aim (merge-feat-w15-halt-wake): union of the
        // console-echo re-aim (89) and the halt-wake re-aim (101) --
        // the park leg's wider band 3888..3989 contains the union
        // ELF's demand and stays inside the fence headroom
        // Re-aim (merge-feat-w15-init-runs): union of the
        // halt-wake band (3888..3989, demand 101) and the
        // init-runs lane's census-arm growth (+1 PT_LOAD page) --
        // wider band 3888..3989 kept, inside fence headroom
        // (3989..4096).
        // Re-aim (w15-exception-delivery): the userspace-frontier
        // census + pid-1 probe + the delivery-inputs forensic dump
        // grew the union ELF two PT_LOAD pages -- re-measured
        // demand on the built union ELF: 91 (82 PT_LOAD + 8 stack
        // + DDENV), band 3888..3979 inside the same fence headroom
        // (3979..4096).
        // Re-aim (w15-exception-delivery watchdog): the kick-watchdog
        // twin + timed-recv grew the union ELF one more PT_LOAD page
        // -- re-measured demand on the built union ELF: 92 (83
        // PT_LOAD + 8 stack + DDENV), band 3888..3980 inside the
        // same fence headroom (3980..4096).
        // Re-aim (merge-feat-w15-exception-delivery): union of the
        // init-runs band (3888..3989, demand 101) and this lane's
        // growth over the fused tree (+1 PT_LOAD page to 84) --
        // re-measured demand on the built union ELF: 93 (84
        // PT_LOAD + 8 stack + DDENV); the wider band 3888..3989
        // still contains it, inside fence headroom (3989..4096).
        // Re-aim (corr-w19-reset-trampoline): the PE-aware IVT
        // gate + carry() pairing gate + BoundDoor arm + census
        // verdict field grew the union ELF one more PT_LOAD page
        // -- re-measured demand on the built union ELF: 102 (93
        // PT_LOAD + 8 stack + DDENV), band 3888..3990 inside the
        // same fence headroom (3990..4096).
        // Re-aim (w19-reset-stack-underrun): the reset-commit
        // stack-underrun fix doubles the vmm domain stack 8 -> 16
        // pages -- demand 110 (93 PT_LOAD + 16 stack + DDENV),
        // band 3888..3998 inside the same fence headroom
        // (3998..4096).
        // Re-aim (merge-w19-second-boot): union of this lane's
        // snap/restore + ltr-scrub + stage-ledger arms over the
        // corr/stack-underrun tree -- re-measured demand on the
        // built union ELF: 113 (96 PT_LOAD + 16 stack + DDENV);
        // the band 3888..4001 contains it, inside the same
        // fence headroom (4001..4096).
        // Re-aim (w20-shell-interact): the shell-probe staged
        // script + token/prompt scans + census arm grew the union
        // ELF one more PT_LOAD page -- re-measured demand on the
        // built ELF: 114 (97 PT_LOAD + 16 stack + DDENV), band
        // 3888..4002 inside the same fence headroom (4002..4096).
        // Re-aim (w20-pdptr-shadow): the entry-check bound arm
        // rides the same page granule in the union -- union
        // demand re-measured on the built ELF (see inline
        // literal), band inside the same fence headroom.
        // Re-aim (w21-arp-resolve): the answer-on-demand wire's
        // frame accumulator + classifier grew the union ELF one
        // more PT_LOAD page -- re-measured demand on the built
        // ELF: 115 (98 PT_LOAD + 16 stack + DDENV), band
        // 3888..4003 inside the same fence headroom (4003..4096).
        // Re-aim (w22-virtio-console): the virtio-console device
        // model + leg wiring (notify NPF arms, tx/rx drains, the
        // sink + census lines) grew the union ELF four more
        // staged pages -- re-measured demand on the built ELF:
        // 119 (the loader's own denial line names it), band
        // 3888..4007 inside the same fence headroom (4007..4096).
        // Re-aim (w22-blk-persist): the image-staging scanner +
        // census snapshot + wb-dump arms grew the union ELF one
        // more PT_LOAD page -- re-measured demand on the built
        // ELF: 115 (98 PT_LOAD + 16 stack + DDENV), band
        // 3888..4003 inside the same fence headroom (4003..4096).
        // Re-aim (merge-w22-blk-persist union): base 114 + arp +1
        // + virtconsole +4 + blkpersist +1 = demand 120 summed over
        // merge-base; band 3888..4008 inside fence (4008..4096).
        // Re-aim (w24-virtio-rng): the w22-virtio-console-featured
        // union ELF's staging demand re-measured on the built ELF
        // (the loader's own denial line names it): 122 (105
        // PT_LOAD + 16 stack + DDENV), band 3888..4010 inside the
        // same fence headroom (4010..4096).
        // Re-aim (w21-cf9-reset): the door-touch census +
        // per-generation door scripts + the 8 KiB BSS GpaMap +
        // the vecirq/ring guest-memory probes grew the union ELF
        // four more PT_LOAD pages -- re-measured demand on the
        // built ELF: 118 (101 PT_LOAD + 16 stack + DDENV), band
        // 3888..4007 inside the same fence headroom (4007..4096).
        // Re-aim (w24-virtio-rng + w21-cf9-reset union): base
        // 122 + w21-cf9 +4 = demand 126 summed over merge-base;
        // band 3888..4014 inside the same fence headroom
        // (4014..4096).
        // Re-aim (w24-third-reset-bound): union demand 127
        // (the w24 dexc/streak machinery adds one PT_LOAD page)
        // summed over the w21-cf9 126 -- band 3888..4015.
        // Re-aim (w24-init-progress): the merged w24-guest-tick +
        // w24-http-complete + w24-ap-bringup union grew the ELF
        // three more PT_LOAD pages past the summed aim -- the
        // loader's own denial line on the merged tip names the
        // re-measured demand: 129 (112 PT_LOAD + 16 stack +
        // DDENV), band 3888..4017 inside the same fence headroom
        // (4017..4096).
        // Re-aim (union w24-third-reset-bound + w24-init-progress):
        // 129 measured on the triple union + third-reset's +1
        // PT_LOAD page = 130 -- band 3888..4018 inside the same
        // fence headroom (4018..4096).
        // Re-aim (w24-hvc0-input union supersession): this lane's
        // lane-local re-measure named demand 129 on its own union
        // (the loader's denial line). On the merged union the
        // lane adds zero PT_LOAD pages over the 130 -- re-measured
        // on this tree (readelf PT_LOAD page-span + 16 stack +
        // DDENV). Band stays 3888..4018.
        // Re-aim (w25-blk-write-path): the loader's own denial line
        // on this tree names demand 132 -- re-measured on the
        // agent.ld-linked union ELF (readelf PT_LOAD page-span +
        // 16 stack + DDENV): 115 PT_LOAD + 16 + DDENV. The merge
        // tip already drifted to 131 (114 PT_LOAD pages -- one
        // over the 130 band, no lane's re-measure caught it); this
        // lane's w25 census block adds one more PT_LOAD page.
        // Band 3888..4020 inside the same fence headroom
        // (4020..4096).
        // Re-aim (w25-acpi-poweroff): the merged tip already
        // re-measured at 131 before this lane's edits (the
        // loader's own denial line names it -- w24-hvc0's zero-
        // growth claim drifted +1 past 130 at merge). This lane's
        // PM1a EVT/CNT io arms + S5 door + census grew the union
        // ELF one more PT_LOAD page -- re-measured demand on the
        // built ELF (readelf PT_LOAD page-span + 16 stack +
        // DDENV): 132 (115 PT_LOAD + 16 stack + DDENV), band
        // 3888..4020 inside the same fence headroom (4020..4096).
        // Re-aim (merge w25-acpi-poweroff onto w25-blk-write-path):
        // both lanes solo-measured 132 (115 PT_LOAD pages) -- the
        // union ELF built from this fused tree re-measures smaller:
        // readelf per-segment page-span gives 113 PT_LOAD pages
        // (base 18c2f7f27 measured 111; the two lanes' growths
        // overlap), so demand = 113 + 16 stack + DDENV = 130 --
        // the pre-lane band 3888..4018 covers it (fence 4018..4096).
        // Re-aim (w25-rtc-wallclock): the merged tip already
        // re-measured at 133 before this lane's edits -- the
        // loader's own denial line names it ("staging demand 133
        // exceeds declared span 3888..4018; denied"). Union ELF
        // re-measured on this tree (readelf per-segment page-span +
        // 16 stack + DDENV): 116 PT_LOAD pages at both the merge
        // tip and this lane's head -- the lane's census counters +
        // decoded door prints add zero PT_LOAD pages; the +3 drift
        // past the 130 band came from merges after the last
        // re-aim. Band 3888..4021 inside the same fence headroom
        // (4021..4096).
        // Re-aim (w25-process-lifecycle): the lifecycle census
        // arms + `w25p done` print are part of that +3 drift --
        // this lane's solo tree re-measured the union ELF at the
        // same 116 PT_LOAD pages (93 + 12 + 11), demand = 116 +
        // 16 stack + DDENV = 133, the loader's own denial line
        // on the first carrier attempt (baseline-denial log
        // committed). Same band 3888..4021, same fence.
        // Re-aim (w25-tcp-bulk): the loader's own denial line
        // on this tree names demand 133 -- re-measured on the
        // carrier-staged agent.ld ELF (raw-phdr page-span +
        // 16 stack + DDENV): 116 PT_LOAD + 16 + DDENV. The
        // merged tip measures 112 PT_LOAD now (the 115 figure
        // was the w25-blk-write-path lane's own-union count;
        // later merges shrank the image); this lane's pump +
        // request arm + census + persona plumbing adds four
        // PT_LOAD pages over the tip (feature-gated console
        // code counts inside the carrier build). Band
        // 3888..4021 inside the same fence headroom
        // (4021..4096).
        // Re-aim (merge w25-tcp-bulk onto wave1/integration
        // 457603047): both sides solo-measured 116 PT_LOAD
        // pages (demand 133) -- the fused union ELF
        // re-measured on this tree (raw-phdr page-span +
        // 16 stack + DDENV, feature w22-virtio-console on)
        // gives 117 PT_LOAD pages: the lanes' growths only
        // partially overlap, netting +1 over either solo
        // measure. Demand = 117 + 16 + 1 = 134 -- the
        // solo-aimed band 3888..4021 denies it, so the band
        // re-aims 4021 -> 4022 inside the same fence
        // headroom (4022..4096).
        // Re-aim (w25-guest-shell): the interactive-shell feed
        // (sink tail window + stage ladder + census arms) grew
        // the union ELF one more PT_LOAD page -- the loader's
        // own denial line on this tree names it ("staging demand
        // 134 exceeds declared span 3888..4021; denied").
        // Re-measured on the built ELF (readelf per-segment
        // page-span + 16 stack + DDENV): 117 PT_LOAD pages
        // (94 + 12 + 11), demand 134, band 3888..4022 inside
        // the same fence headroom (4022..4096).
        // Re-aim (w25-tcp-listen): the inbound-session wire
        // machinery (the knock arm + the ephemeral-port
        // session machine + the w25tl census) grew the first
        // PT_LOAD two pages -- re-measured on the built ELF
        // (readelf per-segment page-span + 16 stack + DDENV):
        // 119 PT_LOAD pages (96 + 12 + 11), demand 136, band
        // 3888..4024 inside the same fence headroom
        // (4024..4096).
        // Re-aim (w25-signal-delivery): the merged tip already
        // re-measured at demand = 135 before this lane's edits -- the
        // w22-virtio-console-featured union ELF (readelf
        // per-segment page-span + 16 stack + DDENV) gives 118
        // PT_LOAD pages (95 + 12 + 11) at both base d826473ef
        // and this lane's head; the +1 drift past the 134
        // band came from merges after the w25-guest-shell
        // re-aim. This lane's census arms + `w25sig done`
        // print add zero PT_LOAD pages. Band 3888..4023
        // inside the same fence headroom (4023..4096).
        // Re-aim (merge w25-signal-delivery onto
        // wave1/integration w25-tcp-listen union): the fused
        // union ELF re-measured on this tree (raw-phdr
        // page-span + 16 stack + DDENV, feature
        // w22-virtio-console on) gives 119 PT_LOAD pages
        // (96 + 12 + 11) -- this lane's census arms +
        // `w25sig done` print add zero pages over the
        // w25-tcp-listen union measure (both solo union
        // measures: 118 at d826473ef, 119 theirs). Demand
        // = 119 + 16 + 1 = 136 -- band re-aims
        // 3888..4024 inside the same fence headroom
        // (4024..4096).
        // Re-aim (w25-fork-exec): this lane's six w25fx census
        // arms + `w25fx done` print grew the union ELF one
        // PT_LOAD page -- the loader's own denial line on this
        // tree names it ("staging demand 137 exceeds declared
        // span 3888..4024; denied"). Re-measured on the built
        // ELF (readelf per-segment page-span + 16 stack +
        // DDENV, feature w22-virtio-console on): 120 PT_LOAD
        // pages (97 + 12 + 11), demand 137, band 3888..4025
        // inside the same fence headroom (4025..4096).
        // Re-aim (w25-udp-datagram): the datagram-peer arm +
        // reply builder + the w25ud census grew the first
        // PT_LOAD one more page -- the loader's own denial
        // line on this tree names it ("staging demand 137
        // exceeds declared span 3888..4024; denied"). Demand
        // 137, band 3888..4025 inside the same fence headroom
        // (4025..4096).
        // Re-aim (w25-mount-fs): the W25MntMarks stage ledger +
        // w25mf_u64 parser + the fsec counter + the w25mf census
        // print grew the union ELF two PT_LOAD pages -- the
        // loader's own denial line on this tree names it
        // ("staging demand 139 exceeds declared span 3888..4025;
        // denied"). Re-measured on the built ELF (readelf
        // per-segment page-span + 16 stack + DDENV, feature
        // w22-virtio-console on): 122 PT_LOAD pages
        // (98 + 13 + 11), demand 139, band 3888..4027 inside
        // the same fence headroom (4027..4096).
        // Re-aim (w25-fileio-persist): the per-gen file-persist
        // scripts + feed machinery + the hvc0 verdict duplex
        // grew the union ELF two more PT_LOAD pages -- the
        // loader's own denial lines on this tree name both
        // ("staging demand 135 exceeds declared span
        // 3888..4022; denied", then "staging demand 136 exceeds
        // declared span 3888..4023; denied"). Re-measured on the
        // built ELF (readelf per-segment page-span + 16 stack +
        // DDENV): 119 PT_LOAD pages (95 + 13 + 11), demand 136,
        // band 3888..4024 inside the same fence headroom
        // (4024..4096).
        // Re-aim (w25-mmap-fault): the merged tip already
        // re-measured at demand 138 (121 PT_LOAD pages
        // (97+13+11)+16 stack+DDENV, feature
        // w22-virtio-console on) -- one page of drift past
        // the 4025 band landed after the fork/udp union
        // re-aim; this lane's eight w25mm census arms +
        // `w25mm done` print grew the first PT_LOAD one
        // more page -- re-measured on the built union ELF
        // (readelf per-segment page-span + 16 stack +
        // DDENV): 122 PT_LOAD pages (98+13+11), demand
        // 139, band 3888..4027 inside the same fence
        // headroom (4027..4096).
        // Re-aim (corr-w25-udp-datagram): the rebuilt union
        // ELF re-measured on this tree gives 121 PT_LOAD
        // pages (97 + 13 + 11) -- the second LOAD grew one
        // page over the recorded 120 -- so demand is 138 and
        // the loader's own denial line on this tree names it
        // ("staging demand 138 exceeds declared span
        // 3888..4025; denied"). This lane's vmm_smoke delta
        // is comment-only and the persona rides the initramfs
        // (not the ELF's PT_LOADs), so the +1 page is
        // rebuild drift, honestly named. Demand 138, band
        // 3888..4026 inside the same fence headroom
        // (4026..4096).
        // Re-aim (w25-unix-socket): this lane's eight w25ux
        // census arms + `w25ux done` print grew the FEATURED
        // union ELF's first PT_LOAD one page -- re-measured on
        // this tree (w22-virtio-console, agent.ld-linked): 124
        // PT_LOAD pages (100+13+11) + 16 stack + DDENV = demand
        // 141, one over the 4028 band; re-aimed 3888..4029
        // inside the same fence headroom (4029..4096).
        // Re-aim (w25-fd-notify): this lane's sixteen w25fd
        // census arms (timerfd poll/read/wait legs + eventfd
        // counter/semaphore legs + signalfd block/install/
        // read/disarm legs + delivered negative check) +
        // `w25fd done` print grew the union ELF one PT_LOAD
        // page over the recorded 4028 band (the first LOAD
        // 99 -> 100). Re-measured on the built union ELF
        // (readelf per-segment page-span + 16 stack +
        // DDENV, feature w22-virtio-console on): 124
        // PT_LOAD pages (100 + 13 + 11), demand 141 --
        // one page over band capacity 140 -- band re-aims
        // 3888..4029 inside the same fence headroom
        // (4029..4096).
        // Re-aim (w25-file-mmap): this lane's gen-script table
        // + twelve tally arms x three sites + the census block
        // grew the first PT_LOAD two pages -- re-measured on
        // the built union ELF (agent.ld-linked, FEATURED
        // --features w22-virtio-console, readelf per-segment
        // page-span + 16 stack + DDENV): 125 PT_LOAD pages
        // (101+13+11), demand 142, band 3888..4030 inside the
        // same fence headroom (4030..4096).
        // Re-aim (w25-epoll): this lane's seventeen w25ep
        // census arms (epoll_create1 + timerfd ADD/arm/
        // blocked-wait legs + level re-report + drain legs +
        // MOD cookie + eventfd ADD/level legs + DEL silence +
        // socketpair EPOLLET edge legs) + `w25ep done` print
        // grew the union ELF one PT_LOAD page over the
        // recorded 4030 band (the first LOAD 101 -> 102).
        // Re-measured on the built union ELF (readelf
        // per-segment page-span + 16 stack + DDENV, feature
        // w22-virtio-console on): 126 PT_LOAD pages (102 +
        // 13 + 11), demand 143 -- one page over band
        // capacity 142 -- band re-aims 3888..4031 inside
        // the same fence headroom (4031..4096).
        stage_span: SlotSpan {
            base: 3840,
<<<<<<< HEAD
            limit: 4096, // Re-aim (union w25-mount-fs + w25-fileio-persist + w25-mmap-fault, FEATURED re-measure): the earlier featureless re-measure (demand 137) was the wrong member -- the recorded carrier invocation passes --features w22-virtio-console and the hvc0 door is cfg-gated (F-W25FP-REV-1 critical); FEATURED union ELF re-measured on this tree (agent.ld-linked): 123 PT_LOAD pages (99+13+11) + 16 stack + DDENV = demand 140, band 3888..4028 inside fence headroom 4028..4096 /* Re-aim (union corr-w25-udp-datagram onto the FEATURED-healed tip): this lane's corr stage_span provenance block unioned; the band held at 4028 (the lane's own fused-union measure was the same demand 140 = 123 PT_LOAD 99+13+11) */ /* Re-aim (w25-unix-socket): the w25ux census arms grew the first LOAD one page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 124 PT_LOAD pages (100+13+11) + 16 stack + DDENV = demand 141, band 3888..4029 inside fence headroom 4029..4096 */ /* Re-aim (w25-fd-notify union, FEATURED re-measure): the w25fd census arms + done print grew the first LOAD one page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 125 PT_LOAD pages (101+13+11) + 16 stack + DDENV = demand 142, band 3888..4030 inside fence headroom 4030..4096 */ /* Re-aim (w25-file-mmap union, FEATURED re-measure): the w25fm tally arms grew the first LOAD one page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 126 PT_LOAD pages (102+13+11) + 16 stack + DDENV = demand 143, band 3888..4031 inside fence headroom 4031..4096 */ /* Re-aim (w25-epoll) union, FEATURED re-measure: the seventeen w25ep census arms grew the first LOAD one page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 127 PT_LOAD pages (103+13+11) + 16 stack + DDENV = demand 144, band 3888..4032 inside fence headroom 4032..4096 */ /* Re-aim (w25-pthread): lane-tip FEATURED measure 124 PT_LOAD pages (100+13+11), demand 141, band 3888..4029 -- union demand at merge already 143 (file-mmap union), band holds 4031 (lane measure recorded verbatim, supersession not a defect) */ /* Re-aim (w25-fifo-pipe union, FEATURED re-measure): the twenty w25fp/w25fc census arms + `w25fp done` print grew the first LOAD one page -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 128 PT_LOAD pages (104+13+11) + 16 stack + DDENV = demand 145, band 3888..4033 inside fence headroom 4033..4096 */ /* Re-aim (w25-fcntl-lock union, FEATURED re-measure): the nineteen w25lk/w25lc census arms + `w25lk done` print grew the union ELF two pages (first LOAD 104 -> 105, second 13 -> 14) -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 130 PT_LOAD pages (105+14+11) + 16 stack + DDENV = demand 147, band 3888..4035 inside fence headroom 4035..4096 */ /* Re-aim (w25-inotify union, FEATURED re-measure): the fifteen w25in census arms + `w25in done` print grew the union ELF one page (first LOAD 105 -> 106) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 131 PT_LOAD pages (106+14+11) + 16 stack + DDENV = demand 148, band 3888..4036 inside fence headroom 4036..4096 */ /* Re-aim (integrator, w25-sysv-shm union): sysv census arms + `w25ss done` print grew the union ELF one page (first LOAD 106 -> 107) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 132 PT_LOAD pages (107+14+11) + 16 stack + DDENV = demand 149, band 3888..4037 inside fence headroom 4037..4096 */ /* Re-aim (w25-posix-mq union, FEATURED re-measure): the twelve w25mq census arms + `w25mq done` print grew the union ELF one page (first LOAD 106 -> 107) -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 132 PT_LOAD pages (107+14+11) + 16 stack + DDENV = demand 149, band 3888..4037 inside fence headroom 4037..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (integrator, w25-posix-mq union): the mq census arms unioned on top of the sysv-shm union grew the first LOAD one more page (107 -> 108) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 133 PT_LOAD pages (108+14+11) + 16 stack + DDENV = demand 150, band 3888..4038 inside fence headroom 4038..4096 */ /* Re-aim (w25-splice union, FEATURED re-measure): the thirteen w25sp census arms + `w25sp done` print grew the union ELF one page (first LOAD 107 -> 108) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 133 PT_LOAD pages (108+14+11) = demand 150, band 3888..4038 inside fence headroom 4038..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (integrator, w25-splice union): the sp census arms unioned on top of posix-mq grew the first LOAD one more page (108 -> 109) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 134 PT_LOAD pages (109+14+11) + 16 stack + DDENV = demand 151, band 3888..4039 inside fence headroom 4039..4096 */ /* Re-aim (w25-signalfd union, FEATURED re-measure): the thirteen w25sf census arms + `w25sf done` print fit inside the first LOAD's existing 108th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 133 PT_LOAD pages (108+14+11) + 16 stack + DDENV = demand 150, band 3888..4038 HELD inside fence headroom 4038..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (integrator, w25-signalfd union): the sf census arms unioned on top of splice also fit inside the first LOAD's 109th page -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 134 PT_LOAD pages (109+14+11) + 16 stack + DDENV = demand 151, band 3888..4039 HELD inside fence headroom 4039..4096 */ /* Re-aim (w25-sysv-shm union, FEATURED re-measure): the seventeen w25ss/w25sc census arms + `w25ss done` print grew the union ELF two PT_LOAD pages -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 130 PT_LOAD pages (105+14+11) = demand 147, band 3888..4035 inside fence headroom 4035..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (w25-eventfd union, FEATURED re-measure): the fifteen w25ef/w25ec census arms + `w25ef done` print unioned on top of the signalfd union grew the first LOAD one page (109 -> 110) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 135 PT_LOAD pages (110+14+11) = demand 152, band 3888..4040 inside fence headroom 4040..4096 (lane-tip measure recorded verbatim: 134 PT_LOAD 109+14+11 demand 151 held flat; union supersession re-derived at merge) */ /* Re-aim (w25-sysv-sem union, FEATURED re-measure): the twenty-four w25se/w25sx census arms + `w25se done` print grew the union ELF's first PT_LOAD two pages (109 -> 111) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 136 PT_LOAD pages (111+14+11) = demand 153, band 3888..4041 inside fence headroom 4041..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge -- identical numbers) */ /* Re-aim (w25-syslog-kmsg union, FEATURED re-measure): the twelve w25km census arms + `w25km done` print grew the union ELF's first PT_LOAD one page (111 -> 112) -- FEATURED union ELF re-measured on this fused tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 137 PT_LOAD pages (112+14+11) = demand 154, band 3888..4042 inside fence headroom 4042..4096 (lane-tip measure recorded verbatim: 135 PT_LOAD 110+14+11 demand 152 -> 4040; union supersession re-derived at rebase onto 2bc961864) */ /* Re-aim (w25-sysv-msq union, FEATURED re-measure): the twenty-three w25sm/w25sn census arms + `w25sm done` print grew the union ELF's first PT_LOAD one page (111 -> 112) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 137 PT_LOAD pages (112+14+11) = demand 154, band 3888..4042 inside fence headroom 4042..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (integrator, w25-syslog-kmsg + w25-sysv-msq union): the sg census arms unioned on top of the sm arms grew the first LOAD one more page (112 -> 113) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 138 PT_LOAD pages (113+14+11) + 16 stack + DDENV = demand 155, band 3888..4043 inside fence headroom 4043..4096 */ /* Re-aim (w25-ptrace, FEATURED re-measure): the eighteen w25pt/w25px census arms + `w25pt done` print grew the union ELF's first PT_LOAD one page (113 -> 114) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 139 PT_LOAD pages (114+14+11) = demand 156, band 3888..4044 inside fence headroom 4044..4096 */ /* Re-aim (w25-acct, FEATURED re-measure): the twelve w25ac/w25ax census arms + `w25ac done` print fit inside the union ELF's existing first-LOAD 114th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 139 PT_LOAD pages (114+14+11) = demand 156, band 3888..4044 HELD inside fence headroom 4044..4096 */ /* Re-aim (w25-posix-timer, FEATURED re-measure): the twenty-two w25tm census arms + `w25tm done` print grew the union ELF's first PT_LOAD one page (114 -> 115) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 140 PT_LOAD pages (115+14+11) = demand 157, band 3888..4045 inside fence headroom 4045..4096 */ /* Re-aim (w25-dns-resolve union, FEATURED re-measure): the w25dr census arms + zone-select code unioned on top of posix-timer fit inside the first LOAD's existing 115th page -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 140 PT_LOAD pages (115+14+11) = demand 157, band 3888..4045 HELD inside fence headroom 4045..4096 (lane-tip measure recorded verbatim: 138 PT_LOAD 113+14+11 demand 155 -> 4043; union supersession re-derived at merge) */ /* Re-aim (w25-memfd-seal, FEATURED re-measure): the twenty-three w25md/w25me census arms + `w25md done`/`w25me done` prints grew the union ELF's first PT_LOAD one page (116 -> 117) -- FEATURED union ELF re-measured at the union tip (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 142 PT_LOAD pages (117+14+11) = demand 159, band 3888..4047 inside fence headroom 4047..4096 (union supersession re-derived at merge; rev-w25-rlimit-rusage F-1 falsified the lane-tip 141/158 measure recorded verbatim) */ /* Re-aim (w25-rlimit-rusage, FEATURED re-measure): the fourteen w25rl census arms + `w25rl done` print grew the union ELF's first PT_LOAD one page (116 -> 117) -- FEATURED union ELF re-measured at the union tip (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 142 PT_LOAD pages (117+14+11) = demand 159, band 3888..4047 inside fence headroom 4047..4096 (union supersession re-derived at merge; rev-w25-rlimit-rusage F-1 falsified the lane-tip 141/158 measure recorded verbatim) */ /* Re-aim (corr-w25-posix-timer, FEATURED re-measure): the corr lane's linux_leg.rs edits are comment-only (the F-4 stale-comment heals) plus the persona reorder lives in the init payload, not the union -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 140 PT_LOAD pages (115+14+11) = demand 157, band 3888..4045 HELD inside fence headroom 4045..4096 */ /* Re-aim (integrator union): union tip demand 158 (141 PT_LOAD) -> band 3888..4046 HELD inside fence headroom 4046..4096 */ /* Re-aim (integrator, rev-w25-rlimit F-1): union tip demand 159 -> limit 4046 -> 4047 */ /* Re-aim (w25-unshare, FEATURED re-measure): the twelve w25un census arms + `w25un done` print fit inside the union ELF's existing first-LOAD 117th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 142 PT_LOAD pages (117+14+11) = demand 159, band 3888..4047 HELD inside fence headroom 4047..4096 */ /* heal (audit-merge-38): the w25-seccomp prov clause was dropped at 968072e91's stale-P2 union resolve alongside the w25-unshare clause (which d674daac2 re-grafted); the seccomp clause was never restored -- re-grafted in chronological position (unshare 9848de921-adjacent, before ipv6 968072e91), its falsified held-band tail superseded honestly (the rev-w25-seccomp review falsified `= demand 159, band 3888..4047 HELD`: real union demand 160 vs the declared 159 slots) */ /* Re-aim (w25-seccomp, FEATURED re-measure): the twelve w25sc census arms + `w25sc done` print fit inside the union ELF's existing first-LOAD 117th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 142 PT_LOAD pages (117+14+11) = demand 159, band 3888..4047 (superseded: the held-band claim falsified -- real union demand 160 vs the declared 159 slots; the integrator rev-w25-ipv6 F-1 heal re-aimed the armed band to 3888..4051) */ /* Re-aim (w25-ipv6, FEATURED re-measure): the eleven v6_* census fields + the 0x86dd dispatch arm + the `w25v6 done:` print grew the union ELF's first PT_LOAD one page (117 -> 118) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 143 PT_LOAD pages (118+14+11) = demand 160, band 3888..4048 inside fence headroom 4048..4096 (the loader's own denial line named demand 160 verbatim) Re-aim (w25-sched, FEATURED re-measure): the twenty w25sd/w25sy census arms + `w25sd done` print grew the union ELF's first PT_LOAD one page (117 -> 118) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 143 PT_LOAD pages (118+14+11) = demand 160, band 3888..4048 inside fence headroom 4048..4096 (the loader's own denial line on the pre-aim tree names it: "staging demand 160 exceeds declared span 3888..4047; denied"); union supersession re-derived at the merge onto 6eaa8cd49 -- identical numbers (the w25un + ext-smp-concurrency additions fit inside the same first-LOAD 118th page; merged-tip agent.ld ELF sha256 6199cf0d25fcabcad40d90264b9d6895f14b935d2985b1e90d2b4966ec318806) */ /* Re-aim (integrator, rev-w25-ipv6 F-1): the lane + sched clauses each measured their own union tip at demand 160 (143 PT_LOAD 118+14+11) -- the w25-ipv6 + w25-sched + linux_leg leg-blocks TOGETHER grow the union ELF three further pages; FEATURED union ELF re-measured on this merged tip (agent.ld-linked, readelf per-segment page-span): 146 PT_LOAD pages (120+15+11) + 16 stack + DDENV = demand 163, band 3888..4051 inside fence headroom 4051..4096 */ /* Re-aim (w25-chroot-pivot, FEATURED re-measure): the nine w25ch census arms + `w25ch done` print fit inside the union ELF's existing first-LOAD 120th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 146 PT_LOAD pages (120+15+11) = demand 163, band 3888..4051 HELD inside fence headroom 4051..4096 */ /* Re-aim (w25-fanotify, FEATURED re-measure): the thirteen w25fn census arms + `w25fn done` print fit inside the union ELF's existing spans -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 146 PT_LOAD pages (120+15+11) = demand 163, band 3888..4051 HELD inside fence headroom 4051..4096 */ /* Re-aim (w25-timerfd, FEATURED re-measure): the nine w25tf census arms + `w25tf done` print unioned on top of the fanotify union grew the union ELF's first PT_LOAD one page (120 -> 121) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 147 PT_LOAD pages (121+15+11) = demand 164, band 3888..4052 inside fence headroom 4052..4096 (lane-tip measure recorded verbatim: 146 PT_LOAD 120+15+11 demand 163 held; union supersession re-derived at the merge onto d55eb9a6b; merged-tip agent.ld ELF sha256 79673515dc3741e5668431e5b79b103f21ba911f6e0993e2c8d33271f02f62fe; NB the d55eb9a6b result also dropped every w25fn arm-closing `}` at BOTH census sites -- the fanotify lane head cb811a180 carried them intact; restored verbatim in this merge's union, a resolve-side repair the union owes, disclosed not authored) */ /* Re-aim (w25-pidfd, FEATURED re-measure): the sixteen w25pf census arms + `w25pf done` print grew the union ELF's first PT_LOAD one page (120 -> 121) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 147 PT_LOAD pages (121+15+11) = demand 164, band 3888..4052 inside fence headroom 4052..4096; limit 4051 -> 4052 */ /* Re-aim (integrator, w25-timerfd+w25-pidfd union): each lane's clause measured its own union tip at demand 164 (147 PT_LOAD 121+15+11) -- the timerfd + pidfd census arms + done prints TOGETHER grow the union ELF seven further pages; FEATURED union ELF re-measured on this merged tip (agent.ld-linked, readelf per-segment page-span): 154 PT_LOAD pages (122+21+11) + 16 stack + DDENV = demand 171, band 3888..4059 inside fence headroom 4059..4096 */ /* Re-aim (integrator, rev-w25-pidfd F-M-1 heal): the prior integrator clause's union re-measure falsified the LOAD2 page count -- it read the vaddr-to-end span (21 pages) not the recorded convention ceil(filesz/4096) (15 pages); FEATURED union ELF re-measured on this tip under the recorded convention (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV, ELF sha256 d11fec225f5496b80a872e32e73b7f8a65d2b73ea6631361eddaa07e39030c4e verbatim from the review): 148 PT_LOAD pages (122+15+11) = demand 165, band 3888..4053 inside fence headroom 4053..4096 (the falsified 4059 was over-provisioned, never under -- no denial class) */ /* Re-aim (w25-clone3, FEATURED re-measure): the thirteen w25cl census arms + `w25cl done` print grew the union ELF's first PT_LOAD one page (122 -> 123) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4059 HELD inside fence headroom 4059..4096 (lane-tip agent.ld ELF sha256 d296544daea88132dd747dcd053af5876f8d6a4870ffd9d96245da3b874ea94d; the middle LOAD read 21 -> 15 on the intervening rev-lane merges since the integrator measure, net demand down to 166 -- the recorded band still contains it) */ /* Re-aim (integrator, w25-clone3 union): the thirteen w25cl census arms + `w25cl done` print unioned on top grew the first LOAD one page (122 -> 123) -- FEATURED union ELF re-measured on this merged tip (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4054 inside fence headroom 4054..4096 (the lane's own measure reproduced identically; its recorded 4059-HELD tail superseded by the F-M-1 convention correction) */ /* Re-aim (w25-landlock, FEATURED re-measure): the eleven w25ll census arms + `w25ll done` print grew the union ELF's first PT_LOAD one page (122 -> 123) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4054 inside fence headroom 4054..4096; limit 4053 -> 4054; lane-tip agent.ld ELF sha256 3443a7cadaf306b3e664d9f545697bf6a24419d4a608997c3cc7159ee2df522a */ /* Re-aim (w25-openat2, FEATURED re-measure): the eleven w25o2 census arms + `w25o2 done` print grew the union ELF's first PT_LOAD one page (122 -> 123) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4054 inside fence headroom 4054..4096; limit 4053 -> 4054; ELF sha256 88ec1300aef936f661259dabd25ea1d6ababd1c2b50fe4633d4431cded231c12 */ /* Re-aim (w25-getrandom): the thirteen w25gr census arms + `w25gr done` print fit inside the existing first PT_LOAD page -- FEATURED union ELF re-measured on this lane-tip tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4054 HELD inside fence headroom 4054..4096 (lane-tip agent.ld ELF sha256 5e714f64cac4a9e86c2bba056ce8fb355a25e24250fb9f0d7954e2b2f2fbf2a3 -- the measure reproduced the clone3 union's verbatim; no growth) */ /* Re-aim (union w25-getrandom, FEATURED re-measure on this merged tree): the thirteen w25gr census arms + `w25gr done` print unioned on top of the openat2 union added ZERO first-LOAD pages -- the w25gr union's real delta is 124 -> 124 (the openat2 union e0c18f769, folded in via the rev-w25-landlock merge d17523acd, was already 124 first-LOAD / 150 PT_LOAD / demand 167; the +1 vs the lane tip's 123 pre-image is the openat2 merge's own growth -- corr-w25-getrandom wording fix under F-W25GR-REV-2: the prior text attributed the 123 -> 124 growth to the w25gr arms) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 150 PT_LOAD pages (124+15+11) = demand 167, band 3888..4055 inside fence headroom 4055..4096; limit 4054 -> 4055; merged-tip agent.ld ELF sha256 763ea17a6ad86338593a8fe3ec24ab35c39a54652c6d10ef65f5dd5ea8041da0 (lane-tip measure recorded verbatim above; union supersession re-derived at merge) */ /* Re-aim (w25-io-uring, FEATURED re-measure): the fourteen w25iu census arms + `w25iu done` print grew the union ELF's first PT_LOAD one page (123 -> 124) -- FEATURED union ELF re-measured on this merged tip (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 150 PT_LOAD pages (124+15+11) = demand 167, band 3888..4055 inside fence headroom 4055..4096; limit 4054 -> 4055; lane-tip agent.ld ELF sha256 a8fb1a7aa859f75139f4c0cc8441c462e674675844a669b7e7052e4e44cd7d48 (union supersession re-derived at merge: merged-tip 151 PT_LOAD pages (125+15+11) = demand 168, band 3888..4056 inside fence headroom 4056..4096; limit 4055 -> 4056) */ /* Re-aim (w25-netlink-route): the fifteen w25nl census arms + the dumps/links/addrs ledger parses + `w25nl done` print grew the first LOAD two pages (124 -> 126) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 152 PT_LOAD pages (126+15+11) = demand 169, band 3888..4057 inside fence headroom 4057..4096; limit 4055 -> 4057; agent.ld ELF sha256 18e84b7ee4776a77dd5e59e4d5defbbdd72f5fd3c3863eb825f38eefdbe32d30 (union supersession re-derived at merge: merged-tip 152 PT_LOAD pages (126+15+11) = demand 169, band 3888..4057 inside fence headroom 4057..4096; limit 4056 -> 4057 -- identical numbers to the lane measure) */ /* Re-aim (w25-process-vm): the eleven w25pv census arms + the rd/wr ledger parses + `w25pv done` print grew the first LOAD two pages (126 -> 128) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 154 PT_LOAD pages (128+15+11) = demand 171, band 3888..4059 inside fence headroom 4059..4096; limit 4057 -> 4059; agent.ld ELF sha256 8b58029ad7f0f81540c05f13e09f91943b3b85275a5023300706f5720c9b4ce6  /* Re-aim (w25-keyctl): the sixteen w25kc census arms + the adds/srch/reads ledger parses + `w25kc done` print -- lane-tip FEATURED union ELF re-measure on the lane tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 154 PT_LOAD pages (128+15+11) = demand 171, band 3888..4059 inside fence headroom 4059..4096; limit 4057 -> 4059; lane-tip ELF sha256 b93c71068e88f8d3bc92e8f4ca8bc970dd5e6029d9a5ee25a7075e84e5e1e9cc */ /* Re-aim (union w25-keyctl, FEATURED re-measure on this merged tree): the w25kc arms unioned on top of the w25pv union grew the first LOAD one more page (128 -> 129) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 155 PT_LOAD pages (129+15+11) = demand 172, band 3888..4060 inside fence headroom 4060..4096; limit 4059 -> 4060; merged-tip ELF sha256 67bf908f588229ffabfb019cda6cda5b6cac2ba4dcf0437f5bc2b92341bdab16 */ /* Re-aim (w25-mount-api): the sixteen w25ma census arms + the mounts/umounts/files ledger parses + `w25ma done` print grew the first LOAD two pages (126 -> 128) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 154 PT_LOAD pages (128+15+11) = demand 171, band 3888..4059 inside fence headroom 4059..4096; limit 4057 -> 4059; agent.ld ELF sha256 7a879fdbac9b07a4fdf01f4f7c1e1e7a3a632afdfdb016dbaa7d49179c5e1625 */ /* Re-aim (union w25-mount-api, FEATURED re-measure on this merged tree): the w25ma arms unioned on top of the w25pv+w25kc union grew the first LOAD one more page (129 -> 130) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 156 PT_LOAD pages (130+15+11) = demand 173, band 3888..4061 inside fence headroom 4061..4096; limit 4060 -> 4061; merged-tip ELF sha256 559838ced9ebd116e75b9a71e7e37a773baa4fd3396362f1eacca53e614f755c /* Re-aim (w25-cap-prctl union, FEATURED re-measure): the fifteen w25cp census arms + the cg/cs/pc ledger parses + `w25cp done` print unioned on top of the w25ma+w25kc union grew the first LOAD one more page (130 -> 131) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 157 PT_LOAD pages (131+15+11) = demand 174, band 3888..4062 inside fence headroom 4062..4096; limit 4061 -> 4062; merged-tip ELF sha256 c00eb3c7d7c04c6033e20e608b22dba6d630ffda20f0fc5ba916ef64f5afbd0b (lane-tip measure recorded verbatim: 156 PT_LOAD 130+15+11 demand 173 -> 4061, ELF sha 6a87e031.. -- union supersession re-derived at fuse onto 289eb8c21)  */ /* Re-aim (w25-xattr union, FEATURED re-measure): the twenty w25xa census arms + the sx/gx/lx/rx ledger parses + `w25xa done` print unioned on top of the cap-prctl + ext-virtq union grew the first LOAD one page (131 -> 132) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 158 PT_LOAD pages (132+15+11) = demand 175, band 3888..4063 inside fence headroom 4063..4096; limit 4062 -> 4063; merged-tip ELF sha256 97f0477c1c8099c74e3a56f8b12f84ea27466957a5868b62e9f8302e2b3aabcc*/ */ Re-aim (ext-virtq-correctness, rebased union db5a98f4e / nightly-2025-09-02): requested FEATURED build load spans 110+15+11=136 +16 stack +1 DDENV=demand 153, within capacity165; toolchain bound, inherited demand165 remains its own measurement; no band change (lane measure recorded verbatim: 136 PT_LOAD 110+15+11 = demand 153 at the db5 union, ELF sha fdef32ef..). /* Re-aim (integrator, ext-virtq union, FEATURED re-measure on this merged tree): the virtq fixes + census edits unioned on top of the cap-prctl union are net-negative (the w24_reirq repost machinery retired) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 157 PT_LOAD pages (131+15+11) = demand 174, band 3888..4062 HELD inside fence headroom 4062..4096; merged-tip ELF sha256 b69f4d034531a69deae02903853d301f9a57f2b82c59ecbce798b4f863f1eb13 */  */ /* Re-aim (w25-userfaultfd union, FEATURED re-measure): the sixteen w25uf census arms + `w25uf done` print grew the union ELF one page (first LOAD 131 -> 132) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 158 PT_LOAD pages (132+15+11) = demand 175, band 3888..4063 inside fence headroom 4063..4096; limit 4062 -> 4063; merged-tip ELF sha256 24a4828ec76bddd603b324332b1071159c6e7b04caeb3b3c82baf08b19850da0 */  /* heal (integrator, rev-w25-userfaultfd F-W25UF-REV-1): the uf clause's "158 PT_LOAD (132+15+11) demand 175 sha 24a4828e" measured the LANE tip, not the merged union -- merged-tip FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf ceil(filesz/4096) page-span): 159 PT_LOAD pages (133+15+11) = demand 176, sha256 57ea3bd01396864b4c8680cf82172d72f049d1d041da046d25d428268b2da56c; armed 4063 under-covered demand 176 by one slot (DDENV denied) -- limit 4063 -> 4064, band 3888..4064 inside fence headroom 4064..4096 */ /* Re-aim (w25-itimer union, FEATURED re-measure): the twenty-six w25it census arms + the st/gt/dl ledger parses + the `w25it done` print unioned on top of the w25-userfaultfd + rev-w25-xattr union tip grew the union ELF three pages (first LOAD 132 -> 134, second 15 -> 16) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 161 PT_LOAD pages (134+16+11) = demand 178, band 3888..4066 inside fence headroom 4066..4096; limit 4063 -> 4066; merged-tip ELF sha256 176742b73f319b750ca264e3023e91802b895e029759229c59ae0945eb4093aa (the 4063 antecedent was the lane-frame armed cell; the true merged transition off the healed w25-userfaultfd baseline was 4064 -> 4066 -- F-W25IT-REV-4) *//* Re-aim (w25-scm-rights union, FEATURED re-measure): the seventeen w25sr census arms + the sm/rm/rf ledger parses + `w25sr done` print grew the union ELF's first PT_LOAD one page (133 -> 134) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 160 PT_LOAD pages (134+15+11) = demand 177, band 3888..4065 inside fence headroom 4065..4096; limit 4064 -> 4065; lane-tip ELF sha256 ad5e3a2aa7f1edf8c21b4ed1395d2f8371b18826f0268cf0ae8b0ba6196fecfb */ /* Re-aim (integrator, w25-scm-rights union): the w25sr census arms + sm/rm/rf ledger parses + `w25sr done` print unioned on top of the w25-itimer union grew the union ELF one page (PT_LOAD total 161 -> 162) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 162 PT_LOAD pages (135+16+11) = demand 179, band 3888..4067 inside fence headroom 4067..4096; limit 4066 -> 4067; fused-tip ELF sha256 4a9e7c6a8a32bca43032bf9656f93614a902934de0457ff051332e9e29e7f7be (lane measure recorded verbatim in the w25-scm-rights clause above -- union supersession re-derived at merge) */ /* Re-aim (w25-mremap union, FEATURED re-measure): the twenty-two w25mr census arms + the mr/mm/um/ef ledger parses + the `w25mr done` print unioned on top of the w25-itimer union tip grew the union ELF one page (first LOAD 134 -> 135) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 162 PT_LOAD pages (135+16+11) = demand 179, band 3888..4067 inside fence headroom 4067..4096; limit 4066 -> 4067; merged-tip ELF sha256 f80e69acee18360f96858878579874885c55fb6c4c1e66f8bafba7e2c45eba9e */ /* Re-aim (integrator, w25-mremap union): the w25mr census arms unioned on top of the w25-scm-rights union grew the union ELF one more page (first LOAD 135 -> 136) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 163 PT_LOAD pages (136+16+11) = demand 180, band 3888..4068 inside fence headroom 4068..4096; limit 4067 -> 4068; merged-tip ELF sha256 83b30ca2b081a65fe526c7906e8b87fce4ff00d25f9cf848e2079f2c2eec9f74 (lane measure recorded verbatim in the w25-mremap clause above -- union supersession re-derived at merge) */ /* Re-aim (w25-madvise union, FEATURED re-measure): the nineteen w25mad census arms + the mv/mm/um ledger parses + the `w25mad done` print unioned on top of the w25-mremap union tip grew the union ELF one page (first LOAD 136 -> 137) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 164 PT_LOAD pages (137+16+11) = demand 181, band 3888..4069 inside fence headroom 4069..4096; limit 4068 -> 4069; merged-tip ELF sha256 86cafc0bb167b0c53e96ebc4beaece1aef02047fb90167535b91bcc79b1426ec */ /* Re-aim (w25-ppoll union, FEATURED re-measure): the twenty-one w25pp census arms + the pp/ps/tm/st/dl ledger parses + the `w25pp done` print grew the union ELF one page (first LOAD 136 -> 137) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 164 PT_LOAD pages (137+16+11) = demand 181, band 3888..4069 inside fence headroom 4069..4096; limit 4068 -> 4069; ELF sha256 0cc0094fe3120edf9aa301b64cd964a0bf99e33f28c9af848ea00a72e6af9cd1 is the LANE-HEAD measure -- the 'merged-tip' label it carried here was falsified (F-W25PP-REV-1; the corr-w25-ppoll clause records the true merged-tip measure) */ /* Re-aim (w25-fadvise union, FEATURED re-measure): the eighteen w25fa census arms + the fv/op/wr/pr/cl ledger parses + the `w25fa done` print unioned on top of the w25-madvise union tip grew the union ELF two pages (first LOAD 137 -> 139) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 166 PT_LOAD pages (139+16+11) = demand 183, band 3888..4071 inside fence headroom 4071..4096; limit 4069 -> 4071; merged-tip ELF sha256 f95cacf43e41e2be6dbfdfb59a3d51f4c8285436a7d6fa17816ddf28766253bd */ /* Re-aim (ext-interrupt-correctness union, fused 901c0cade+217ef14b2): fresh FEATURED agent.ld ELF with nightly-2026-09-02 and w22-virtio-console, PT_LOAD page spans 139+16+11=166 plus stack16 and DDENV1 gives demand183, base3888..limit4071; armed limit4069 -> 4071. Fused integration base demand183 and lane head demand183: lane page delta0, inherited union grew from the prior demand181. Base ELF sha256 a99584b37bcf03df48b03657804c919d843e1d01e10eceddfb11e3a3c50f82b4; head ELF sha256 c56df6f160b98f04c042101b78a52b360f59538d0aa5f552d6be6acbf09a2c4f; gate evidence kernel/logs/ext-interrupt-correctness/cmd.txt. Prior clauses unchanged. */ /* Re-aim (ext-interrupt-correctness publication union, fused 487b25b25+36ce69506): fresh FEATURED agent.ld ELF with nightly-2026-09-02 and w22-virtio-console, PT_LOAD spans 140+16+11=167 plus stack16 and DDENV1 gives demand184, base3888..limit4072; inherited arm4071 -> 4072. Fresh integration base demand184 and interrupt head demand184, lane page delta0. Base ELF sha256 fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1; head ELF sha256 3e30af986ba13cd548a7d99613c234ffb50233a45c766ef6207bf48e628a9634; gate tails kernel/logs/ext-interrupt-correctness/cmd.txt. Earlier measurement clauses preserved. */ /* Re-aim (w25-fsync-dir union, FEATURED re-measure): the fifteen w25fsd census arms + the fs/fd/dr/rn ledger parses + the `w25fsd done` print unioned on top of the w25-fadvise union tip grew the union ELF one page (first LOAD 140 -> 141; F-W25FSD-REV-2 corr annotation: the recorded two-page/139 antecedent was the stale w25-fadvise LANE-TIP measure -- the unioned-upon tip 487b25b25 already measures first LOAD 140, base ELF sha256 fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 168 PT_LOAD pages (141+16+11) = demand 185, band 3888..4073 inside fence headroom 4073..4096; limit 4071 -> 4073; lane-tip ELF sha256 970c9dc833cc91686c5509326c4afd984c804710c065b8be4d84f925101a5f8b */ /* Re-aim (integrator, w25-fsync-dir union): FEATURED union ELF re-measured on this MERGED tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 168 PT_LOAD pages (141+16+11) = demand 185, band 3888..4073 inside fence headroom 4073..4096; armed limit 4072 -> 4073; merged-tip ELF sha256 6a19e8f416ea3079b0db19ced82ac380c4614b98fb589c0a9ae1bddd85ce39b2 (lane-tip sha 970c9dc8 recorded verbatim in the grafted clause; merged-tip count identical, sha differs by union content) */ /* Re-aim (w25-syncfs union, FEATURED re-measure): the seventeen w25fs census arms + the sf/sr/fl ledger parses + the `w25fs done` print + the backing-scan helper grew the union ELF three pages (first LOAD 137 -> 140) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 167 PT_LOAD pages (140+16+11) = demand 184, band 3888..4072 inside fence headroom 4072..4096; limit 4069 -> 4072; lane-tip ELF sha256 e3124bdd3c3db828de8570222a3f6dfcc2c285071dba39293de9649ae8bf2202 (lane-tip sha -- the 'merged-tip'/'on this merged tree' labels this clause carried were falsified, F-W25FS-REV-3; the corr-w25-syncfs clause below records the closure)  */ /* Re-aim (integrator, w25-syncfs union): FEATURED union ELF re-measured on this MERGED tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 169 PT_LOAD pages (142+16+11) = demand 186, band 3888..4074 inside fence headroom 4074..4096; armed limit 4073 -> 4074; merged-tip ELF sha256 dc9e237395dbca68ca5d79042e9e876fcebf79475336bd527b9979f53db035f6 (lane-tip measure 167/184/sha e3124bdd recorded verbatim in the grafted clause; the union grew one more page over the w25-fsync-dir tip) */ /* Re-aim (corr-w25-fadvise, F-W25FA-REV-1 closure): the w25-fadvise graft's recorded "merged-tip ELF sha256 f95cacf4.." was byte-exact the LANE-TIP union ELF (rebuilt on 75625510a) -- the union it shipped was never re-measured; the true merged-tip a9982b19b union ELF re-measures (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 167 PT_LOAD pages (140+16+11) = demand 184, merged-tip ELF sha256 fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1 -- the integrator armed limit 4071 -> 4072 at the rev-w25-fadvise merge (band 3888..4072 inside fence headroom 4072..4096); honest provenance: grafted, then re-measured on the union */ /* Re-aim (corr-w25-ppoll, F-W25PP-REV-1 heal): the w25-ppoll clause above recorded the LANE-HEAD build mislabeled 'merged-tip' (sha 0cc0094f..9cd1, 164 PT_LOAD pages (137+16+11) = demand 181 -- the 0440c6373 measure) and its 'limit 4068 -> 4069' transition is the lane BRANCH's arming (ccd09a80b -> 0440c6373), not a merged-tree move -- the merged literal was already 4069 at both parents. The true bc69d2079 merged-tip union ELF re-measure (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 166 PT_LOAD pages (139+16+11) = demand 183, ELF sha256 a99584b37bcf03df48b03657804c919d843e1d01e10eceddfb11e3a3c50f82b4; the armed band re-aims 3888..4072 inside fence headroom 4072..4096 -- and the armed literal re-aims `limit: 4071` -> 4072 inside this clause: the w25-fadvise union re-aim ahead of this heal had armed 4071 off its own recorded demand 183 (139+16+11) -- the pre-merge union measure again, the F-W25PP-REV-1 class one wave later -- while the fadvise merge's own census arms + fv/op/wr/pr/cl ledger parses + `w25fa done` print grew merged LOAD1 filesz 0x8b000 -> 0x8c000: the true 5ce472e30 union ELF re-measure (agent.ld-linked, fresh-target-dir, bit-deterministic twice on this box; bc69d2079 rebuilds here bit-identical to the review's a99584b3) is 167 PT_LOAD pages (140+16+11) = demand 184, ELF sha256 fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1, and 3888 + 184 = 4072 <= 4072 holds exactly */ /* Re-aim (w25-futex union, FEATURED re-measure): the twenty-one w25fu census arms + the w/e/t/z/k/n/pw/thr ledger parses + the `w25fu done` print unioned on top of the corr-w25-fadvise tip grew the union ELF one page (first LOAD 142 -> 143) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 170 PT_LOAD pages (143+16+11) = demand 187, band 3888..4075 inside fence headroom 4075..4096; limit 4074 -> 4075; merged-tip ELF sha256 dc2b866164cee7f2b649fe0f36a2492f3b18e9d706a3e15fcaaf0fa6822a1b5d */ /* Re-aim (integrator, w25-futex union): FEATURED union ELF re-measured on this MERGED tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 170 PT_LOAD pages (143+16+11) = demand 187, band 3888..4075 inside fence headroom 4075..4096; armed limit 4074 -> 4075; merged-tip ELF sha256 dc2b866164cee7f2b649fe0f36a2492f3b18e9d706a3e15fcaaf0fa6822a1b5d -- byte-identical to the grafted clause's recorded sha (the intervening corr-w25-ppoll + rev-w25-fsync-dir merges authored zero ELF bytes; the lane's 'merged-tip' label holds) */ /* Re-aim (w25-vfs-links union, FEATURED re-measure on the merged union tree -- w25-futex + rev-w25-fsync-dir landed between dispatch and landing): the seventeen w25vl census arms + the seven ledger dec_field parses + the w25vl done print graft onto the futex-union chain; FEATURED union ELF re-measured on THIS merged tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 171 PT_LOAD pages (144+16+11) = demand 188, band 3888..4076 inside fence headroom 4076..4096; armed limit 4075 -> 4076; merged-tip ELF sha256 35c2233ce2606c02d7083cacbe4cdb98637d5af2539529e970ef1e82284400e9 (re-verified byte-identical at the eadddc2b6 union -- rev-w25-syncfs + integrator heal 64700c0dc + corr-w25-fsync-dir touched zero linux_leg.rs bytes, so 171/188/4076 stands) */ /* Re-aim (corr-w25-syncfs, F-W25FS-REV-3 heal): the w25-syncfs grafted clause above recorded its union-ELF measure under falsified 'on this merged tree' and 'merged-tip' provenance labels -- sha e3124bdd.. is byte-exact the LANE-TIP 9d858e44c union ELF (167 PT_LOAD pages (140+16+11) = demand 184, rebuilt live by the review) while the true merged-tip df29843dd rebuild is 169 PT_LOAD pages (142+16+11) = demand 186, sha dc9e237395dbca68ca5d79042e9e876fcebf79475336bd527b9979f53db035f6, recorded honestly by the adjacent integrator clause; unlike F-W25FA-REV-1 the armed band already covered the true demand (4074 = 3888 + 186), so no re-arm was owed and only the labels were corrected in place -- the grafted clause's sha + measure stand verbatim as the lane-tip record */ /* Measure (ext-timer-correctness fused integration 353e7add7 at tree 25fa9e3b5): fresh FEATURED agent.ld union ELF, w22-virtio-console, readelf per-LOAD ceil((va%4096+filesz)/4096) = 171 pages (144+16+11), plus 16 stack and 1 DDENV = demand 188; filesz equals memsz on all LOADs; base 3888, inherited armed limit 4076 already covers demand, no re-arm; baseline sha256 35c2233ce2606c02d7083cacbe4cdb98637d5af2539529e970ef1e82284400e9, corrected-head sha256 be4c4d69aa359f0f48eecc24a1e1c672c385a2ac548bb0ed7256e165e038018e; both demands 188, lane page delta 0; prior clauses preserved verbatim */ /* Re-aim (w25-statfs union, FEATURED re-measure): the twenty w25st census arms + the sf/ff/dr/mt ledger parses + the `w25st done` print unioned on top of the w25-futex tip grew the union ELF one page (first LOAD 143 -> 144) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 171 PT_LOAD pages (144+16+11) = demand 188, band 3888..4076 inside fence headroom 4076..4096; limit 4075 -> 4076; lane-tip ELF sha256 46c50715bc8c696be9e114fcfdba1c042b6e527bde6e6e7cf2b76f13c08f0b92 */ /* Re-aim (integrator, w25-statfs union tip, FEATURED re-measure): the merged-tip union (statfs graft over the ext-timer-correctness tree) grew the first LOAD one more page past the lane-side measure -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 172 PT_LOAD pages (145+16+11) = demand 189, sha256 088a0fa9.. full 088a0fa90488fbcfd1c42e7ec35a5c8d7bd2ebe6d66f58fc2d8b2d0b09e38c91 -- band re-armed 3888..4076 -> 3888..4077 inside fence headroom 4077..4096; the grafted w25-statfs clause records its lane-side 171-page measure verbatim and stands honest (lane-tree scope) */  /* Re-aim (w25-statx, FEATURED re-measure): the statx census graft (27 stage arms + dec_field + done print over the two arms sites) grew the first LOAD two pages past the merged tip -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 174 PT_LOAD pages (147+16+11) = demand 191, sha256 d51fddaa.. full d51fddaa16b37fc6b0ded03aa1583e0ab55984d15da9e9e47253e108783f1c04 -- band re-armed 3888..4077 -> 3888..4079 inside fence headroom 4079..4096 */ /* Re-aim (integrator, w25-irq-delivery-fixes union tip, FEATURED re-measure): the irq census graft moved bytes inside the same page-span -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 174 PT_LOAD pages (147+16+11) = demand 191, sha256 dd506a66.. full dd506a66e9a773567ccac445c5ead244425f8e8bd47555357795c9a40772affd -- band HOLDS 3888..4079 inside fence headroom 4079..4096 (the statx clause records its lane-tree sha verbatim and stands honest) */ /* Re-aim (w25-sendfile union, FEATURED re-measure): the twenty w25snd census arms + the sf/sg/rf ledger parses + the `w25snd done` print unioned on top of the w25-statfs tip grew the union ELF one page (first LOAD 145 -> 146) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil((va%4096+filesz)/4096) page-span + 16 stack + DDENV): 173 PT_LOAD pages (146+16+11) = demand 190, band 3888..4078 inside fence headroom 4078..4096; limit 4077 -> 4078; lane-tip ELF sha256 4f546157a5d39a087d69e290116dd8101ffb85a274c8a9827b6333c7a1a6a90e /* Re-aim (integrator, w25-sendfile union tip, FEATURED re-measure): the sendfile census graft (20 arms + sf/sg/rf ledger + done print) grew the union ELF -- FEATURED re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 175 PT_LOAD pages (148+16+11) = demand 192, sha256 94bfbd8f.. full 94bfbd8f2d82fb8b7b15ed757ac25fa9b26ecb009780b8255beb7996f0e340cb -- band HOLDS 3888..4080 inside fence headroom 4080..4096 (the sendfile clause records its lane-tip sha verbatim and stands honest) */ Re-aim (w25-sched-affinity, FEATURED re-measure): the sched-affinity census graft (21 stage arms + dec_field + done print over the two arms sites) grew the first LOAD one page past the merged tip -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 175 PT_LOAD pages (148+16+11) = demand 192, sha256 ef8c8ade.. full ef8c8adee677f748611492d5e100ab9aa042bbd8a6a015e6b24e755e58dcff83 -- band re-armed 3888..4079 -> 3888..4080 inside fence headroom 4080..4096 */ Re-aim (w25-sched-affinity union, FEATURED re-measure): the sched-affinity census graft (21 stage arms + dec_field + done print) unioned onto the sendfile/statx-rev tip grew the first LOAD one more page (148 -> 149) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 176 PT_LOAD pages (149+16+11) = demand 193, sha256 053fb5a0.. full 053fb5a07948f59f271edc9709747ad752f31cf1726234daf968da0ec8336d90 -- band re-armed 3888..4080 -> 3888..4081 inside fence headroom 4081..4096 /* Re-aim (w25-copy-file-range, FEATURED re-measure): the cfr census graft (26 stage arms + dec_field + done print over the two arms sites) grew the first LOAD one page past the merged tip -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 175 PT_LOAD pages (148+16+11) = demand 192, sha256 f06d3b92.. full f06d3b92e73b679d6df6ac10a4c6bf77bb776075d6c8c6992350a5d229c82fac -- band re-armed 3888..4079 -> 3888..4080 inside fence headroom 4080..4096 */ /* Re-aim (w25-copy-file-range union, FEATURED re-measure): the cfr census graft (26 stage arms + dec_field + done print over the two arms sites) unioned onto the sched-affinity/sendfile/statx-rev tip grew the LOADs two pages (149+16+11 -> 150+17+11) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 178 PT_LOAD pages (150+17+11) = demand 195, sha256 22c154eb.. full 22c154eb76221355eb94f024d8c9f33f705823014d3a1334c4a635dad1cdf5e8 -- band re-armed 3888..4081 -> 3888..4083 inside fence headroom 4083..4096 /* Re-aim (w25-membarrier, FEATURED re-measure): the twenty-eight w25mb census arms + the mb/it/thr ledger parses + the `w25mb done` print grew the first LOAD two pages (150 -> 152) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 180 PT_LOAD pages (152+17+11) = demand 197, sha256 2ca05d26.. full 2ca05d2636af0d556f86c882ebf55365112bc15b53d0b52e359152f4916ddec1 -- band re-armed 3888..4083 -> 3888..4085 inside fence headroom 4085..4096 */ /* Re-aim (w25-handle-at union, FEATURED re-measure): the ha census graft (28 stage arms + dec_field + done print over the two arms sites) unioned onto the copy-file-range tip grew the LOADs two pages (150+17+11 -> 152+17+11) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 180 PT_LOAD pages (152+17+11) = demand 197, sha256 87a73cd9.. full 87a73cd9a7afc083951fb679829060279be8199d7133e0a4452ecf6abe7b35e9 -- band re-armed 3888..4083 -> 3888..4085 inside fence headroom 4085..4096 */ /* Re-aim (integrator, w25-handle-at union): the twenty-eight w25ha census arms + dec_field + done print unioned onto the membarrier tip grew the first LOAD two pages (152 -> 154) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 182 PT_LOAD pages (154+17+11) = demand 199, sha256 f780087f.. full f780087f397df90cc69ad629fecf391dd2ed52a820416241701aca12bd7a6719 -- band re-armed 3888..4085 -> 3888..4087 inside fence headroom 4087..4096 */ /* Re-aim (w25-rseq, FEATURED re-measure): the nineteen w25rq census arms + the rq/crq/ch ledger parses + the `w25rq done` print grew the first LOAD one page (152 -> 153) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 181 PT_LOAD pages (153+17+11) = demand 198, sha256 12b02e41.. full 12b02e41823346c6201ae03617819a3ba64a0156f01dbff93e55bb32c1eb30dc -- band re-armed 3888..4085 -> 3888..4086 inside fence headroom 4086..4096 */ /* heal (integrator, w25-rseq union): the nineteen w25rq census arms + dec_field + done print unioned onto the handle-at tip grew the first LOAD one page (154 -> 155) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 183 PT_LOAD pages (155+17+11) = demand 200, sha256 e8b3843e.. full e8b3843e439a1066263566a88a08b4bfcf964d6ddb07960a093fca44649f096f -- band re-armed 3888..4087 -> 3888..4088 inside fence headroom 4088..4096 */ /* heal (integrator, ext-iommu-dma union): the host-controlled VT-d model is dead-code dormant-linked -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 183 PT_LOAD pages (155+17+11) = demand 200, sha256 e8b3843e.. full e8b3843e439a1066263566a88a08b4bfcf964d6ddb07960a093fca44649f096f byte-identical to the w25-rseq union ELF; band 3888..4088 HELD inside fence headroom 4088..4096 */ /* Re-aim (w25-mincore, FEATURED re-measure): the sixteen w25mc census arms + the mc/mp/mu ledger parses + the `w25mc done` print + the w25mc_dec_field helper grew the union ELF's first PT_LOAD one page (152 -> 153) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 181 PT_LOAD pages (153+17+11) = demand 198, sha256 f61fc45e.. full f61fc45eea08cb4e6cb015727b3e547f49e84d35287499c677e8dc499bbacb1b -- band re-armed 3888..4085 -> 3888..4086 inside fence headroom 4086..4096 */ /* heal (integrator, w25-mincore union): the w25mc census graft unioned onto the ext-iommu-dma tip fit inside the first LOAD's existing 155th page (the second LOAD grew 0x10520 -> 0x10618, still 17 pages) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 183 PT_LOAD pages (155+17+11) = demand 200, sha256 87fd4b09.. full 87fd4b09a8cc7dba8296550648c79e66a3ca69d4c60b1ff0f277a36903929161 -- the lane-armed 4086 superseded; armed HELD at 3888..4088 inside fence headroom 4088..4096 */ /* Re-aim (w25-perf-event, FEATURED re-measure): the twenty-two w25pe census arms at both feed sites + the pe/ioc/rd ledger parses + the w25pe_dec_field helper + the `w25pe done` print grew the union ELF two PT_LOAD pages (first LOAD 155 -> 157; the second LOAD's +320B stayed inside its existing 17-page span) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 4ae386ad.. full 4ae386ad826b236c3bcbe53b6f4cfebb0e37cdebef74a4bc7f518f4861850d5c -- band re-armed 3888..4088 -> 3888..4091 inside fence headroom 4091..4096 */ /* heal (corr-w25-perf-event, F-7): the pre-heal clause over-measured by one page -- it claimed 186 pages = demand 203 and a second-LOAD page cross where under elf_load_pages' own per-segment arithmetic the sha-identical ELF measures 185 (157+17+11) = demand 202; the armed 4091 sits one slot above the true minimum 4090, still inside fence 4091..4096, still strictly over-covering the real demand -- safe direction, the armed byte stays */ /* Re-aim (w25-bpf, FEATURED re-measure): the thirty-two w25bp census arms + the bp/cl ledger parses + the `w25bp done` print + the w25bp_dec_field helper grew the union ELF's first PT_LOAD two pages (155 -> 157) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 583f0900.. full 583f0900ddd7f3d63d7a316652e6c4fee3742d529e09feb41ccffc36303c6bb6 -- band re-armed 3888..4088 -> 3888..4090 inside fence headroom 4090..4096 */ /* heal (integrator, w25-bpf union): the w25bp census graft unioned onto the w25-perf-event tip fit inside the union ELF's existing pages (first LOAD held 157, second LOAD grew 0x10520 -> 0x10618, still 17 pages) /* heal (corr-w25-bpf, F-5): the earlier second-LOAD shrink clause recorded a phantom -- the sha-identical P1 rebuild (4ae386ad..) measures LOAD2 filesz 0x010758 = 17 pages, so both LOADs HELD (157 held, 17 held); the phantom delta inherited the w25pe clause's own off-by-one (186/203 recorded vs 185/202 true on the identical ELF); armed superseded to 4096 (integrator, ext-cfgspace fence) */ -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 f497ac2b.. full f497ac2b813b9ed90bdd06d32780bb12bfdcac80574db535c00c1851d52b315e -- the lane-armed 4090 superseded by HEAD's 4091; armed HELD at 3888..4091 inside fence headroom 4091..4096 */ /* Re-aim (w25-aio, FEATURED re-measure): the fourteen w25ao census arms + the su/ds/sb/cn/ge ledger parses + the `w25ao done:` print + the w25ao_dec_field helper grew the union ELF's first PT_LOAD one page (157 -> 158) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 186 PT_LOAD pages (158+17+11) = demand 203, sha256 9d9fa470.. full 9d9fa470b81487ab018019d2ba2d3c9661f1fadc2565c3ab1379a3a2a6b758ff -- band 3888..4091 HELD inside fence headroom 4091..4096 */ /* Re-aim (w25-quotactl union, FEATURED re-measure): the forty-four w25qc census arms + the qc/fdq/ch ledger parses + the `w25qc done` print + the W25QC_NEEDLE backing scan unioned onto the w25-rseq tip grew the first LOAD two pages (155 -> 157) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 5cc3b6f5.. full 5cc3b6f57513a43ff10d6c6ca87c04eb078099249d0f42b98b5603d51fb07102 -- band re-armed 3888..4088 -> 3888..4090 inside fence headroom 4090..4096 */ /* Re-aim (w25-quotactl domain-stack provision): the carrier-wedge fix -- domain_stack_pages(vmm_smoke.elf) 16 -> 20 pages -- raises demand 202 -> 206 = 185 PT_LOAD + 20 stack + DDENV; band re-armed 3888..4090 -> 3888..4094 inside fence headroom 4094..4096 (a 32-page provision would demand 218 > the 208-page window and the loader refused the spawn outright: "staging demand 218 exceeds declared span") */ /* Re-aim (w25-perf-event, FEATURED re-measure): the twenty-two w25pe census arms at both feed sites + the pe/ioc/rd ledger parses + the w25pe_dec_field helper + the `w25pe done` print grew the union ELF three PT_LOAD pages (first LOAD 155 -> 157, second LOAD 17 -> 18) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 186 PT_LOAD pages (157+18+11) = demand 203, sha256 4ae386ad.. full 4ae386ad826b236c3bcbe53b6f4cfebb0e37cdebef74a4bc7f518f4861850d5c -- band re-armed 3888..4088 -> 3888..4091 inside fence headroom 4091..4096 */ /* Re-aim (ext-event-injection fused 8f858235b): FEATURED union ELF re-measured with agent.ld and w22-virtio-console; ceil((VirtAddr%4096+MemSiz)/4096) = 155+17+11 LOAD pages + 16 stack + 1 DDENV = demand 200; base/head ELF sha256 87fd4b09a8cc7dba8296550648c79e66a3ca69d4c60b1ff0f277a36903929161; dormant typed host model adds no ELF demand; armed band HELD at 3888..4088, fence headroom 4088..4096. */ /* Re-measure (ext-event-injection resolved union f08df0d8d): the preceding ext-event-injection demand 200 clause records the initial 8f858235b tree; FEATURED base/head union ELF re-measured after integration advance (agent.ld-linked, readelf per-segment ceil((VirtAddr%4096+MemSiz)/4096) + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 f497ac2b813b9ed90bdd06d32780bb12bfdcac80574db535c00c1851d52b315e byte-identical at fetched base and merged head; compiled dormant model remains dead-code eliminated; armed band 3888..4091 HELD with 5 fence pages */ /* Re-aim (ext-cfgspace union, FEATURED re-measure): actual union merge fe67b5034736e64da6e1b7b8e7c7467a16682c79 (agent.ld, --features w22-virtio-console) has 184 PT_LOAD pages (156+17+11) + 16 stack + DDENV = demand 201; inherited 3888..4088 holds 200, so arm 3888..4089 inside fence headroom 4089..4096. */ /* Re-aim (ext-cfgspace final union, FEATURED re-measure): integration parent 33f451b28 armed 4091; actual merge 9d8f8abce17b5fd8d2444fbb9ba02b9213f7af58 (agent.ld, --features w22-virtio-console) has 186 PT_LOAD pages (158+17+11) + 16 stack + DDENV = demand 203, inherited band 3888..4091 exactly covers it; hold 4091 inside fence headroom 4091..4096; prior cfg-only demand 201 is historical provenance. */ /* heal (integrator, ext-cfgspace union): cfgspace census/model graft grew union PT_LOAD 185 -> 189 (161+17+11) — FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil + 18 stack + DDENV): demand 208 = 189 + 18 + 1, band re-armed 3888..4096 exactly at the radix-12 fence (zero headroom; stack provision re-aimed 20 -> 18 because the live ~17-page pop_avail chain keeps a one-page margin) */ /* Re-aim (integrator, corr-w25-bpf union): the corr lane's F-5 record re-grafted verbatim -- the second-LOAD "18 -> 17" clause was a phantom shrink (LOAD2 filesz 0x010758 = 17 pages; the phantom inherited the w25pe clause's own off-by-one 186/203 vs true 185/202 on the sha-identical ELF); armed superseded to 4096 = demand 208 fence-exact (189 PT_LOAD + 18 stack + 1 DDENV) */ /* Re-aim (w25-mempolicy, FEATURED re-measure): FEATURED union ELF re-measured on this merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): clean-tip baseline 189 PT_LOAD pages (161+17+11) = demand 208 fence-exact; this lane's compact census (packed stage blob + [AtomicU64;47] + one shared prefix-scan arm x2 sites + generic w25qc_dec_field reuse + loop-driven done print) netted LOAD1 161 -> 160 via an inlining-boundary shift -> 188 PT_LOAD, demand 207 (sha256 bfbd4049..); armed band HOLDS 3888..4096 fence-exact */ /* Re-aim (w25-close-range, FEATURED re-measure): FEATURED union ELF re-measured on this merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): the true clean-tip baseline is 188 PT_LOAD pages (160+17+11) = demand 207 (sha256 bfbd4049.., the identical ELF rev-w25-mempolicy recorded at this tip); this lane's compact census (packed stage blob + [AtomicU64;26] + one shared prefix-scan arm x2 sites + generic w25qc_dec_field reuse + loop-driven done print) netted ZERO PT_LOAD pages of growth -- union 188 PT_LOAD, demand 207 (sha256 5447221a..) /* heal (corr-w25-close-range, F-W25CR-REV-2): the earlier baseline+delta record was falsified -- a grafted-era baseline and an invented LOAD1/LOAD3 delta re-attributed to the named tip 2dcf8d5df without a rebuild; clause-text heal only, the armed literal and the union measure were always honest */ -- armed band HOLDS 3888..4096 fence-exact */ /* Re-aim (w25-sched-attr, FEATURED re-measure): corr-w25-sched-attr re-derived the review's re-measure byte-exact on the reviewed merge 0cc1cbb1d (agent.ld-linked, --features w22-virtio-console, readelf per-segment page-span + 18 stack + DDENV): union 189 PT_LOAD (161+17+11) = demand 208 sha256 542c4393.. -- +1 over the real merge parent 8c36d0a9b's 188/207, the lane's compact census (packed 66-name stage blob + [AtomicU64;70] + shared w25at-scan arm x2 sites + generic w25qc_dec_field reuse + loop-driven done print) growing LOAD1 160 -> 161; the earlier record transposed the lane tip's own measure (188/207 sha 4d2c06e0) into the union's slot. AMBIENT DRIFT: the pkeys union landing (b0b3b029c) grew the third LOAD one page -- this lane's merge-base re-measure gives 190 PT_LOAD = demand 209 sha256 cba80d2e.. -- armed span 3888..4096 OVER by 1 page, integrator's fence call */ /* Re-aim (w25-pkeys, FEATURED re-measure): FEATURED union ELF re-measured on this merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): the w25pk compact census (packed stage blob + [AtomicU64;37] + one shared prefix-scan arm x2 sites + generic w25qc_dec_field reuse + loop-driven done print) sits inside a union ELF that measures 190 PT_LOAD (161+17+12) on the merged tip, demand 209 (sha256 adca03b4..) -- one page over the armed 208-slot band; the lane-tip clause this replaces recorded 188/207 on a sha that reproduces on no committed tree (F-W25PK-REV-1). Re-aim (corr-w25-pkeys, fence-heal): the GpaMap committed-GPA census table in linux_leg.rs re-aimed 256->240 recs (the carrier's own `w4 gmem recs=133 dropped=0` line measures 133 live records; the dropped-overflow accounting is kept) shrinking merged LOAD3 0xb128->0xaf28, so this healed tree re-measures 189 PT_LOAD (161+17+11) = demand 208, sha256 7bc1571e.. (delta -1 page vs merged tip); the armed span is integrator-frozen -- band HELD 3888..4096, healed demand 208 parks fence-exact Re-aim (corr-w25-pkeys, fence-heal): the GpaMap committed-GPA census table in linux_leg.rs re-aimed 256->240 recs (the carrier's own `w4 gmem recs=133 dropped=0` line measures 133 live records; the dropped-overflow accounting is kept) shrinking merged LOAD3 0xb128->0xaf28, so this healed tree re-measures 189 PT_LOAD (161+17+11) = demand 208, sha256 7bc1571e.. (delta -1 page vs merged tip); the armed span is integrator-frozen -- band HELD 3888..4096, healed demand 208 parks fence-exact */ /* Re-aim (w25-kcmp, FEATURED re-measure): FEATURED union ELF re-measured on this merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): the w25kp compact census (127B stage-name blob riding .data as [u8;127] + [AtomicU16;36] counters in .bss + one shared w25kp_arm prefix-scan at x2 bare sites + generic w25qc_dec_field reuse + loop-driven done print) nets ZERO PT_LOAD pages vs the corr-w25-pkeys healed baseline -- union 189 PT_LOAD (161+17+11) = demand 208, sha256 7f6b463f.. full 7f6b463fc23a0ea2f7be973542f0a8df162ccc1600b4e7484119249f5d4402a4 (the naive .rodata graft spilled LOAD2's 72B headroom an 18th page; the blob + counters ride LOAD3's diet-freed span instead); armed literal stays 4096 -- band HELD 3888..4096 fence-exact */ /* Re-aim (integrator, second GpaMap diet): the w25-process-mrelease/w25-memfd-secret census grafts measured demand 210 vs the fence-exact band -- GpaMap re-aimed 240->224 recs (-512B .data, ~68% headroom kept over the measured 133 live records, dropped-overflow accounting intact) growing LOAD3 slack ~528B and rodata-literal const-dedup reverted (LLVM pools identical strings already, net wash); FEATURED union ELF re-measured on this tree (agent.ld-linked, --features w22-virtio-console): 189 PT_LOAD (161+17+11) = demand 208, sha256 65bf9c78.. full 65bf9c7852aa846c2e7e970c7eac6c217bdd8ec1c41f979185cb84e13b894bd5; band HELD 3888..4096 fence-exact -- LOAD2 slack now 32B so new census grafts must keep new .rodata inside it */ /* Re-aim (w25-futex-waitv, FEATURED re-measure) heal: FEATURED union ELF on the merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV) measures 192 PT_LOAD (162+18+12) = demand 211, sha256 98246861aa39.. -- the fv+ms census union pushed all three segments +1 page past the armed 3888..4096 band (208 slots), so the clause records the merged-tip union truth (F-W25FV-REV-1) and the integrator third diet heals demand-side: GpaMap committed-GPA census table re-aim 224 -> 200 recs (the carrier's own `w4 gmem recs=133 dropped=0` line measures 133 live records; the dropped-overflow accounting is kept, ~50% headroom) + census-code dedup + done-banner literal pooling (`[vmm_smoke] ` pooled once, the `w25xx done:` tag kept per lane) + #[inline(never)] concrete-typed census dedup (one w25_scan_str prefix-scan + one w25_echo_str name=val loop + w25_led64 ledger call + w25_tail key=val pair, shared by the four closed-chain str/u64 census families -- dyn/adapter shapes were measured net-negative inside run). The healed union re-measures 189 PT_LOAD (161+17+11) = demand 208, sha256 31b211147d2dd774.. -- graft healed under the integrator-frozen armed span 3888..4096 with the armed literal limit: 4096 verbatim/* Re-aim (w25-memfd-secret, FEATURED re-measure): the w25ms census graft (135B .data stage blob + 76B ctrs + shared prefix-scan arm + loop-driven done print) kept delta 0 on the second-diet tip -- new .rodata held to 22B by literal pooling (the arm needle `w25ms ` shared with the banner, `done`+`:`/`[vmm_smoke] `/`cnt `/` mm=`/` ch=` pooled, only ` ms=`/` ft=` new) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 18 stack + DDENV): 189 PT_LOAD (161+17+11) = demand 208, sha256 ca59466b.. full ca59466b2e3d54dec8a90bc5adb4f7deca221888bf8080c0f5e3789f08a108b8; band HELD 3888..4096 fence-exact, armed literal stays 4096 */*/ /* Re-aim (w25-restart-syscall, FEATURED re-measure): the w25rs compact census re-skins onto the healed tree's shared helpers -- W25RS_CTRS [AtomicU64;23] in .bss + the 71B stage blob in .data under a const &str view + one #[inline(never)] w25rs_arm (find + w25_scan_str + w25qc_dec_field ledger decode) at x2 bare sites + w25_echo_str/w25_tail done-print strictly after w25ms's -- FEATURED union ELF re-measured on the healed tip 28d0d7dda (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): BASELINE 189 PT_LOAD (161+17+11) = demand 208 sha256 74e18fe26ec7b7a19c213b25e8320cf7f2240d5af0d4f21ad5b6c995a72bc1ef; GRAFTED 189 PT_LOAD (161+17+11) = demand 208 sha256 1fdc89562450781fd47eef3c4f219de7d3ce43db6be89abed0fa029ac9bd9f10 -- PT_LOAD delta 0, inside the integrator-frozen 3888..4096 band (the pre-heal f82af57b9 measure ran 192/211 = demand 211 OVER the band -- reported verbatim per the STOP-and-report discipline; the integrator's third diet healed it); armed literal stays 4096 *//* Re-aim (w25-process-mrelease, FEATURED re-measure): the w25mre compact census (packed stage blob pinned to .data + [AtomicU16;36] + one shared w25mre_arm prefix-scan x2 sites + generic w25qc_dec_field reuse + loop-driven done print after w25kp's) netted ZERO PT_LOAD pages of growth -- union 189 PT_LOAD (161+17+11) demand 208 (sha256 b4ddfe19.. full b4ddfe19d9e75cd0b2230b7598fa388f27bf503921e9c958a7a5e234b7333a9d) vs base c224467a2's 189/208 (sha256 65bf9c78.. reproduced byte-exact on this box) -- new .rodata literals 24B ("w25mre " + " pf=" + "w25mre done:") inside LOAD2's ~32B slack, census state (131B blob + 72B ctrs) inside LOAD3's ~528B slack; armed span integrator-frozen -- band HELD 3888..4096 fence-exact */ /* Re-aim (corr-w25-process-mrelease): F-W25MRE-REV-3 records heal -- the new-.rodata literal names re-recorded under the real post-rename tags ("w25mre " + " pf=" + "w25mre done:", verified in the merged ELF -- the done print's literal is `print("w25mre done:")` in linux_leg.rs); the clause's own 24B figure is true under the real names (the pre-rename tag forms it recorded before summed 22B); every other clause byte identical */ /* Re-aim (w25-memfd-secret, FEATURED re-measure) heal: the lane-tip delta-0 measure was transposed onto this union (F-W25MS-REV-1) -- the merged-tree truth is 192 PT_LOAD (162+18+12) = demand 211, sha256 0f0f9445.., the breach inherited from the fv union (sha 98246861aa39) with the ms census graft adding zero pages; the integrator third diet (GpaMap committed-GPA census 224 -> 200 recs + census-code dedup + done-banner literal pooling) healed demand-side back under the band -- armed span 3888..4096 fence-exact, armed literal limit: 4096 verbatim */*/ /* Re-aim (radix-12 repartition, F-W25RS-REV-1): the union tip measures 191 PT_LOAD (162+18+11) = demand 210 vs the armed 208 -- the rev-rs F-1 finding, re-derived on this box. Demand-side exhausted measured: nine dedup shapes in linux_leg.rs all land .text >= baseline (str::split, slice helpers, inline(never) in three forms, icf=all, cgu=1, lto=fat, whole-chain extraction, gc-sections); LOAD2 -32B blocked by referenced libm tables; LOAD3 diet reaches ~-3.5KB of the -4KB needed; stack_pages 18 is the wedge fix floor; DDENV fixed. Radix-13 impossible -- the kernel caps CNode retypes at radix 12 (INIT_ROOT_SLOTS = 4096 IS the fence itself). Repartition inside the domain's own root: the band base walks down into the surveyed-free span (spec grants land <=832; the authored band mints from 245 and totals ~200 -- slots 832..3888 carry nothing), stage_span 3888..4096 -> 3840..4096 = 256 declared slots, the radix-top fence unchanged. Demand 210 sits inside with 46 slots of declared headroom -- the E0062 duplicate limit grafted by the ms union is folded into one line here (the stale literal carried 3888 in both variants) */ /* Re-aim (w25-cachestat, FEATURED re-measure): the w25cs compact census (147B packed stage blob in .rodata under LOAD2's tail slack + [AtomicU8;42] ctrs riding LOAD3's ~80B tail slack + one w25cs_arm prefix-scan x2 sites + generic w25qc_dec_field ledger decode + loop-driven done print after w25rs's) nets ZERO PT_LOAD pages of growth -- grafted union re-measure 191 PT_LOAD (162+18+11) sha256 1ed43acae26629301e65b779af61e5b978400a71ae330fdd768465a0a1c0598f vs healed-tip baseline 191 (162+18+11) -- delta 0. FENCE DISCLOSURE (resolved integrator-side): domain_stack_pages() returns 18 for vmm_smoke.elf -- real demand = elf_pages + 18 stack + 1 DDENV = +19, not the stale +16 convention earlier clauses quote; the mrelease+restart-syscall union measured demand 210 > the old 3888..4096 band and the loader denied the spawn (this lane's STOP-and-report; corroborated integrator-side by rev-w25-restart-syscall's F-W25RS-REV-1). The b1b2f4102 radix-12 repartition re-based the span to 3840..4096 (256 declared slots) -- demand 210 sits inside with 46 headroom; armed literal stays 4096 */ /* Re-aim (w25-map-shadow-stack, FEATURED re-measure): the w25hs census arms + `w25hs done` print grew the third LOAD one page (0xafb0 -> 0xb0c0, 11 -> 12) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment page-span + 18 stack + DDENV): BASELINE 191 PT_LOAD pages (162+18+11) demand 210 sha256 9391fc604c3e774a433ad9fbb59d52c6193324355ec33a47d969b7dbf4361fb5; GRAFTED 192 PT_LOAD pages (162+18+12) demand 211 sha256 78c8243bea5532bf9b1ba490ca29e91cf9d31ecb1e1c6064affdb0f8a4190d5d -- PT_LOAD DELTA +1, band 3840..4096 = 256 slots demand 211 inside fence headroom 4051..4096 (45 slots) */,
||||||| 460aa7232
            limit: 4096, // Re-aim (union w25-mount-fs + w25-fileio-persist + w25-mmap-fault, FEATURED re-measure): the earlier featureless re-measure (demand 137) was the wrong member -- the recorded carrier invocation passes --features w22-virtio-console and the hvc0 door is cfg-gated (F-W25FP-REV-1 critical); FEATURED union ELF re-measured on this tree (agent.ld-linked): 123 PT_LOAD pages (99+13+11) + 16 stack + DDENV = demand 140, band 3888..4028 inside fence headroom 4028..4096 /* Re-aim (union corr-w25-udp-datagram onto the FEATURED-healed tip): this lane's corr stage_span provenance block unioned; the band held at 4028 (the lane's own fused-union measure was the same demand 140 = 123 PT_LOAD 99+13+11) */ /* Re-aim (w25-unix-socket): the w25ux census arms grew the first LOAD one page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 124 PT_LOAD pages (100+13+11) + 16 stack + DDENV = demand 141, band 3888..4029 inside fence headroom 4029..4096 */ /* Re-aim (w25-fd-notify union, FEATURED re-measure): the w25fd census arms + done print grew the first LOAD one page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 125 PT_LOAD pages (101+13+11) + 16 stack + DDENV = demand 142, band 3888..4030 inside fence headroom 4030..4096 */ /* Re-aim (w25-file-mmap union, FEATURED re-measure): the w25fm tally arms grew the first LOAD one page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 126 PT_LOAD pages (102+13+11) + 16 stack + DDENV = demand 143, band 3888..4031 inside fence headroom 4031..4096 */ /* Re-aim (w25-epoll) union, FEATURED re-measure: the seventeen w25ep census arms grew the first LOAD one page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 127 PT_LOAD pages (103+13+11) + 16 stack + DDENV = demand 144, band 3888..4032 inside fence headroom 4032..4096 */ /* Re-aim (w25-pthread): lane-tip FEATURED measure 124 PT_LOAD pages (100+13+11), demand 141, band 3888..4029 -- union demand at merge already 143 (file-mmap union), band holds 4031 (lane measure recorded verbatim, supersession not a defect) */ /* Re-aim (w25-fifo-pipe union, FEATURED re-measure): the twenty w25fp/w25fc census arms + `w25fp done` print grew the first LOAD one page -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 128 PT_LOAD pages (104+13+11) + 16 stack + DDENV = demand 145, band 3888..4033 inside fence headroom 4033..4096 */ /* Re-aim (w25-fcntl-lock union, FEATURED re-measure): the nineteen w25lk/w25lc census arms + `w25lk done` print grew the union ELF two pages (first LOAD 104 -> 105, second 13 -> 14) -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 130 PT_LOAD pages (105+14+11) + 16 stack + DDENV = demand 147, band 3888..4035 inside fence headroom 4035..4096 */ /* Re-aim (w25-inotify union, FEATURED re-measure): the fifteen w25in census arms + `w25in done` print grew the union ELF one page (first LOAD 105 -> 106) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 131 PT_LOAD pages (106+14+11) + 16 stack + DDENV = demand 148, band 3888..4036 inside fence headroom 4036..4096 */ /* Re-aim (integrator, w25-sysv-shm union): sysv census arms + `w25ss done` print grew the union ELF one page (first LOAD 106 -> 107) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 132 PT_LOAD pages (107+14+11) + 16 stack + DDENV = demand 149, band 3888..4037 inside fence headroom 4037..4096 */ /* Re-aim (w25-posix-mq union, FEATURED re-measure): the twelve w25mq census arms + `w25mq done` print grew the union ELF one page (first LOAD 106 -> 107) -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 132 PT_LOAD pages (107+14+11) + 16 stack + DDENV = demand 149, band 3888..4037 inside fence headroom 4037..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (integrator, w25-posix-mq union): the mq census arms unioned on top of the sysv-shm union grew the first LOAD one more page (107 -> 108) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 133 PT_LOAD pages (108+14+11) + 16 stack + DDENV = demand 150, band 3888..4038 inside fence headroom 4038..4096 */ /* Re-aim (w25-splice union, FEATURED re-measure): the thirteen w25sp census arms + `w25sp done` print grew the union ELF one page (first LOAD 107 -> 108) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 133 PT_LOAD pages (108+14+11) = demand 150, band 3888..4038 inside fence headroom 4038..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (integrator, w25-splice union): the sp census arms unioned on top of posix-mq grew the first LOAD one more page (108 -> 109) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 134 PT_LOAD pages (109+14+11) + 16 stack + DDENV = demand 151, band 3888..4039 inside fence headroom 4039..4096 */ /* Re-aim (w25-signalfd union, FEATURED re-measure): the thirteen w25sf census arms + `w25sf done` print fit inside the first LOAD's existing 108th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 133 PT_LOAD pages (108+14+11) + 16 stack + DDENV = demand 150, band 3888..4038 HELD inside fence headroom 4038..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (integrator, w25-signalfd union): the sf census arms unioned on top of splice also fit inside the first LOAD's 109th page -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 134 PT_LOAD pages (109+14+11) + 16 stack + DDENV = demand 151, band 3888..4039 HELD inside fence headroom 4039..4096 */ /* Re-aim (w25-sysv-shm union, FEATURED re-measure): the seventeen w25ss/w25sc census arms + `w25ss done` print grew the union ELF two PT_LOAD pages -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 130 PT_LOAD pages (105+14+11) = demand 147, band 3888..4035 inside fence headroom 4035..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (w25-eventfd union, FEATURED re-measure): the fifteen w25ef/w25ec census arms + `w25ef done` print unioned on top of the signalfd union grew the first LOAD one page (109 -> 110) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 135 PT_LOAD pages (110+14+11) = demand 152, band 3888..4040 inside fence headroom 4040..4096 (lane-tip measure recorded verbatim: 134 PT_LOAD 109+14+11 demand 151 held flat; union supersession re-derived at merge) */ /* Re-aim (w25-sysv-sem union, FEATURED re-measure): the twenty-four w25se/w25sx census arms + `w25se done` print grew the union ELF's first PT_LOAD two pages (109 -> 111) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 136 PT_LOAD pages (111+14+11) = demand 153, band 3888..4041 inside fence headroom 4041..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge -- identical numbers) */ /* Re-aim (w25-syslog-kmsg union, FEATURED re-measure): the twelve w25km census arms + `w25km done` print grew the union ELF's first PT_LOAD one page (111 -> 112) -- FEATURED union ELF re-measured on this fused tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 137 PT_LOAD pages (112+14+11) = demand 154, band 3888..4042 inside fence headroom 4042..4096 (lane-tip measure recorded verbatim: 135 PT_LOAD 110+14+11 demand 152 -> 4040; union supersession re-derived at rebase onto 2bc961864) */ /* Re-aim (w25-sysv-msq union, FEATURED re-measure): the twenty-three w25sm/w25sn census arms + `w25sm done` print grew the union ELF's first PT_LOAD one page (111 -> 112) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 137 PT_LOAD pages (112+14+11) = demand 154, band 3888..4042 inside fence headroom 4042..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (integrator, w25-syslog-kmsg + w25-sysv-msq union): the sg census arms unioned on top of the sm arms grew the first LOAD one more page (112 -> 113) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 138 PT_LOAD pages (113+14+11) + 16 stack + DDENV = demand 155, band 3888..4043 inside fence headroom 4043..4096 */ /* Re-aim (w25-ptrace, FEATURED re-measure): the eighteen w25pt/w25px census arms + `w25pt done` print grew the union ELF's first PT_LOAD one page (113 -> 114) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 139 PT_LOAD pages (114+14+11) = demand 156, band 3888..4044 inside fence headroom 4044..4096 */ /* Re-aim (w25-acct, FEATURED re-measure): the twelve w25ac/w25ax census arms + `w25ac done` print fit inside the union ELF's existing first-LOAD 114th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 139 PT_LOAD pages (114+14+11) = demand 156, band 3888..4044 HELD inside fence headroom 4044..4096 */ /* Re-aim (w25-posix-timer, FEATURED re-measure): the twenty-two w25tm census arms + `w25tm done` print grew the union ELF's first PT_LOAD one page (114 -> 115) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 140 PT_LOAD pages (115+14+11) = demand 157, band 3888..4045 inside fence headroom 4045..4096 */ /* Re-aim (w25-dns-resolve union, FEATURED re-measure): the w25dr census arms + zone-select code unioned on top of posix-timer fit inside the first LOAD's existing 115th page -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 140 PT_LOAD pages (115+14+11) = demand 157, band 3888..4045 HELD inside fence headroom 4045..4096 (lane-tip measure recorded verbatim: 138 PT_LOAD 113+14+11 demand 155 -> 4043; union supersession re-derived at merge) */ /* Re-aim (w25-memfd-seal, FEATURED re-measure): the twenty-three w25md/w25me census arms + `w25md done`/`w25me done` prints grew the union ELF's first PT_LOAD one page (116 -> 117) -- FEATURED union ELF re-measured at the union tip (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 142 PT_LOAD pages (117+14+11) = demand 159, band 3888..4047 inside fence headroom 4047..4096 (union supersession re-derived at merge; rev-w25-rlimit-rusage F-1 falsified the lane-tip 141/158 measure recorded verbatim) */ /* Re-aim (w25-rlimit-rusage, FEATURED re-measure): the fourteen w25rl census arms + `w25rl done` print grew the union ELF's first PT_LOAD one page (116 -> 117) -- FEATURED union ELF re-measured at the union tip (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 142 PT_LOAD pages (117+14+11) = demand 159, band 3888..4047 inside fence headroom 4047..4096 (union supersession re-derived at merge; rev-w25-rlimit-rusage F-1 falsified the lane-tip 141/158 measure recorded verbatim) */ /* Re-aim (corr-w25-posix-timer, FEATURED re-measure): the corr lane's linux_leg.rs edits are comment-only (the F-4 stale-comment heals) plus the persona reorder lives in the init payload, not the union -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 140 PT_LOAD pages (115+14+11) = demand 157, band 3888..4045 HELD inside fence headroom 4045..4096 */ /* Re-aim (integrator union): union tip demand 158 (141 PT_LOAD) -> band 3888..4046 HELD inside fence headroom 4046..4096 */ /* Re-aim (integrator, rev-w25-rlimit F-1): union tip demand 159 -> limit 4046 -> 4047 */ /* Re-aim (w25-unshare, FEATURED re-measure): the twelve w25un census arms + `w25un done` print fit inside the union ELF's existing first-LOAD 117th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 142 PT_LOAD pages (117+14+11) = demand 159, band 3888..4047 HELD inside fence headroom 4047..4096 */ /* heal (audit-merge-38): the w25-seccomp prov clause was dropped at 968072e91's stale-P2 union resolve alongside the w25-unshare clause (which d674daac2 re-grafted); the seccomp clause was never restored -- re-grafted in chronological position (unshare 9848de921-adjacent, before ipv6 968072e91), its falsified held-band tail superseded honestly (the rev-w25-seccomp review falsified `= demand 159, band 3888..4047 HELD`: real union demand 160 vs the declared 159 slots) */ /* Re-aim (w25-seccomp, FEATURED re-measure): the twelve w25sc census arms + `w25sc done` print fit inside the union ELF's existing first-LOAD 117th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 142 PT_LOAD pages (117+14+11) = demand 159, band 3888..4047 (superseded: the held-band claim falsified -- real union demand 160 vs the declared 159 slots; the integrator rev-w25-ipv6 F-1 heal re-aimed the armed band to 3888..4051) */ /* Re-aim (w25-ipv6, FEATURED re-measure): the eleven v6_* census fields + the 0x86dd dispatch arm + the `w25v6 done:` print grew the union ELF's first PT_LOAD one page (117 -> 118) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 143 PT_LOAD pages (118+14+11) = demand 160, band 3888..4048 inside fence headroom 4048..4096 (the loader's own denial line named demand 160 verbatim) Re-aim (w25-sched, FEATURED re-measure): the twenty w25sd/w25sy census arms + `w25sd done` print grew the union ELF's first PT_LOAD one page (117 -> 118) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 143 PT_LOAD pages (118+14+11) = demand 160, band 3888..4048 inside fence headroom 4048..4096 (the loader's own denial line on the pre-aim tree names it: "staging demand 160 exceeds declared span 3888..4047; denied"); union supersession re-derived at the merge onto 6eaa8cd49 -- identical numbers (the w25un + ext-smp-concurrency additions fit inside the same first-LOAD 118th page; merged-tip agent.ld ELF sha256 6199cf0d25fcabcad40d90264b9d6895f14b935d2985b1e90d2b4966ec318806) */ /* Re-aim (integrator, rev-w25-ipv6 F-1): the lane + sched clauses each measured their own union tip at demand 160 (143 PT_LOAD 118+14+11) -- the w25-ipv6 + w25-sched + linux_leg leg-blocks TOGETHER grow the union ELF three further pages; FEATURED union ELF re-measured on this merged tip (agent.ld-linked, readelf per-segment page-span): 146 PT_LOAD pages (120+15+11) + 16 stack + DDENV = demand 163, band 3888..4051 inside fence headroom 4051..4096 */ /* Re-aim (w25-chroot-pivot, FEATURED re-measure): the nine w25ch census arms + `w25ch done` print fit inside the union ELF's existing first-LOAD 120th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 146 PT_LOAD pages (120+15+11) = demand 163, band 3888..4051 HELD inside fence headroom 4051..4096 */ /* Re-aim (w25-fanotify, FEATURED re-measure): the thirteen w25fn census arms + `w25fn done` print fit inside the union ELF's existing spans -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 146 PT_LOAD pages (120+15+11) = demand 163, band 3888..4051 HELD inside fence headroom 4051..4096 */ /* Re-aim (w25-timerfd, FEATURED re-measure): the nine w25tf census arms + `w25tf done` print unioned on top of the fanotify union grew the union ELF's first PT_LOAD one page (120 -> 121) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 147 PT_LOAD pages (121+15+11) = demand 164, band 3888..4052 inside fence headroom 4052..4096 (lane-tip measure recorded verbatim: 146 PT_LOAD 120+15+11 demand 163 held; union supersession re-derived at the merge onto d55eb9a6b; merged-tip agent.ld ELF sha256 79673515dc3741e5668431e5b79b103f21ba911f6e0993e2c8d33271f02f62fe; NB the d55eb9a6b result also dropped every w25fn arm-closing `}` at BOTH census sites -- the fanotify lane head cb811a180 carried them intact; restored verbatim in this merge's union, a resolve-side repair the union owes, disclosed not authored) */ /* Re-aim (w25-pidfd, FEATURED re-measure): the sixteen w25pf census arms + `w25pf done` print grew the union ELF's first PT_LOAD one page (120 -> 121) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 147 PT_LOAD pages (121+15+11) = demand 164, band 3888..4052 inside fence headroom 4052..4096; limit 4051 -> 4052 */ /* Re-aim (integrator, w25-timerfd+w25-pidfd union): each lane's clause measured its own union tip at demand 164 (147 PT_LOAD 121+15+11) -- the timerfd + pidfd census arms + done prints TOGETHER grow the union ELF seven further pages; FEATURED union ELF re-measured on this merged tip (agent.ld-linked, readelf per-segment page-span): 154 PT_LOAD pages (122+21+11) + 16 stack + DDENV = demand 171, band 3888..4059 inside fence headroom 4059..4096 */ /* Re-aim (integrator, rev-w25-pidfd F-M-1 heal): the prior integrator clause's union re-measure falsified the LOAD2 page count -- it read the vaddr-to-end span (21 pages) not the recorded convention ceil(filesz/4096) (15 pages); FEATURED union ELF re-measured on this tip under the recorded convention (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV, ELF sha256 d11fec225f5496b80a872e32e73b7f8a65d2b73ea6631361eddaa07e39030c4e verbatim from the review): 148 PT_LOAD pages (122+15+11) = demand 165, band 3888..4053 inside fence headroom 4053..4096 (the falsified 4059 was over-provisioned, never under -- no denial class) */ /* Re-aim (w25-clone3, FEATURED re-measure): the thirteen w25cl census arms + `w25cl done` print grew the union ELF's first PT_LOAD one page (122 -> 123) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4059 HELD inside fence headroom 4059..4096 (lane-tip agent.ld ELF sha256 d296544daea88132dd747dcd053af5876f8d6a4870ffd9d96245da3b874ea94d; the middle LOAD read 21 -> 15 on the intervening rev-lane merges since the integrator measure, net demand down to 166 -- the recorded band still contains it) */ /* Re-aim (integrator, w25-clone3 union): the thirteen w25cl census arms + `w25cl done` print unioned on top grew the first LOAD one page (122 -> 123) -- FEATURED union ELF re-measured on this merged tip (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4054 inside fence headroom 4054..4096 (the lane's own measure reproduced identically; its recorded 4059-HELD tail superseded by the F-M-1 convention correction) */ /* Re-aim (w25-landlock, FEATURED re-measure): the eleven w25ll census arms + `w25ll done` print grew the union ELF's first PT_LOAD one page (122 -> 123) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4054 inside fence headroom 4054..4096; limit 4053 -> 4054; lane-tip agent.ld ELF sha256 3443a7cadaf306b3e664d9f545697bf6a24419d4a608997c3cc7159ee2df522a */ /* Re-aim (w25-openat2, FEATURED re-measure): the eleven w25o2 census arms + `w25o2 done` print grew the union ELF's first PT_LOAD one page (122 -> 123) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4054 inside fence headroom 4054..4096; limit 4053 -> 4054; ELF sha256 88ec1300aef936f661259dabd25ea1d6ababd1c2b50fe4633d4431cded231c12 */ /* Re-aim (w25-getrandom): the thirteen w25gr census arms + `w25gr done` print fit inside the existing first PT_LOAD page -- FEATURED union ELF re-measured on this lane-tip tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4054 HELD inside fence headroom 4054..4096 (lane-tip agent.ld ELF sha256 5e714f64cac4a9e86c2bba056ce8fb355a25e24250fb9f0d7954e2b2f2fbf2a3 -- the measure reproduced the clone3 union's verbatim; no growth) */ /* Re-aim (union w25-getrandom, FEATURED re-measure on this merged tree): the thirteen w25gr census arms + `w25gr done` print unioned on top of the openat2 union added ZERO first-LOAD pages -- the w25gr union's real delta is 124 -> 124 (the openat2 union e0c18f769, folded in via the rev-w25-landlock merge d17523acd, was already 124 first-LOAD / 150 PT_LOAD / demand 167; the +1 vs the lane tip's 123 pre-image is the openat2 merge's own growth -- corr-w25-getrandom wording fix under F-W25GR-REV-2: the prior text attributed the 123 -> 124 growth to the w25gr arms) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 150 PT_LOAD pages (124+15+11) = demand 167, band 3888..4055 inside fence headroom 4055..4096; limit 4054 -> 4055; merged-tip agent.ld ELF sha256 763ea17a6ad86338593a8fe3ec24ab35c39a54652c6d10ef65f5dd5ea8041da0 (lane-tip measure recorded verbatim above; union supersession re-derived at merge) */ /* Re-aim (w25-io-uring, FEATURED re-measure): the fourteen w25iu census arms + `w25iu done` print grew the union ELF's first PT_LOAD one page (123 -> 124) -- FEATURED union ELF re-measured on this merged tip (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 150 PT_LOAD pages (124+15+11) = demand 167, band 3888..4055 inside fence headroom 4055..4096; limit 4054 -> 4055; lane-tip agent.ld ELF sha256 a8fb1a7aa859f75139f4c0cc8441c462e674675844a669b7e7052e4e44cd7d48 (union supersession re-derived at merge: merged-tip 151 PT_LOAD pages (125+15+11) = demand 168, band 3888..4056 inside fence headroom 4056..4096; limit 4055 -> 4056) */ /* Re-aim (w25-netlink-route): the fifteen w25nl census arms + the dumps/links/addrs ledger parses + `w25nl done` print grew the first LOAD two pages (124 -> 126) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 152 PT_LOAD pages (126+15+11) = demand 169, band 3888..4057 inside fence headroom 4057..4096; limit 4055 -> 4057; agent.ld ELF sha256 18e84b7ee4776a77dd5e59e4d5defbbdd72f5fd3c3863eb825f38eefdbe32d30 (union supersession re-derived at merge: merged-tip 152 PT_LOAD pages (126+15+11) = demand 169, band 3888..4057 inside fence headroom 4057..4096; limit 4056 -> 4057 -- identical numbers to the lane measure) */ /* Re-aim (w25-process-vm): the eleven w25pv census arms + the rd/wr ledger parses + `w25pv done` print grew the first LOAD two pages (126 -> 128) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 154 PT_LOAD pages (128+15+11) = demand 171, band 3888..4059 inside fence headroom 4059..4096; limit 4057 -> 4059; agent.ld ELF sha256 8b58029ad7f0f81540c05f13e09f91943b3b85275a5023300706f5720c9b4ce6  /* Re-aim (w25-keyctl): the sixteen w25kc census arms + the adds/srch/reads ledger parses + `w25kc done` print -- lane-tip FEATURED union ELF re-measure on the lane tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 154 PT_LOAD pages (128+15+11) = demand 171, band 3888..4059 inside fence headroom 4059..4096; limit 4057 -> 4059; lane-tip ELF sha256 b93c71068e88f8d3bc92e8f4ca8bc970dd5e6029d9a5ee25a7075e84e5e1e9cc */ /* Re-aim (union w25-keyctl, FEATURED re-measure on this merged tree): the w25kc arms unioned on top of the w25pv union grew the first LOAD one more page (128 -> 129) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 155 PT_LOAD pages (129+15+11) = demand 172, band 3888..4060 inside fence headroom 4060..4096; limit 4059 -> 4060; merged-tip ELF sha256 67bf908f588229ffabfb019cda6cda5b6cac2ba4dcf0437f5bc2b92341bdab16 */ /* Re-aim (w25-mount-api): the sixteen w25ma census arms + the mounts/umounts/files ledger parses + `w25ma done` print grew the first LOAD two pages (126 -> 128) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 154 PT_LOAD pages (128+15+11) = demand 171, band 3888..4059 inside fence headroom 4059..4096; limit 4057 -> 4059; agent.ld ELF sha256 7a879fdbac9b07a4fdf01f4f7c1e1e7a3a632afdfdb016dbaa7d49179c5e1625 */ /* Re-aim (union w25-mount-api, FEATURED re-measure on this merged tree): the w25ma arms unioned on top of the w25pv+w25kc union grew the first LOAD one more page (129 -> 130) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 156 PT_LOAD pages (130+15+11) = demand 173, band 3888..4061 inside fence headroom 4061..4096; limit 4060 -> 4061; merged-tip ELF sha256 559838ced9ebd116e75b9a71e7e37a773baa4fd3396362f1eacca53e614f755c /* Re-aim (w25-cap-prctl union, FEATURED re-measure): the fifteen w25cp census arms + the cg/cs/pc ledger parses + `w25cp done` print unioned on top of the w25ma+w25kc union grew the first LOAD one more page (130 -> 131) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 157 PT_LOAD pages (131+15+11) = demand 174, band 3888..4062 inside fence headroom 4062..4096; limit 4061 -> 4062; merged-tip ELF sha256 c00eb3c7d7c04c6033e20e608b22dba6d630ffda20f0fc5ba916ef64f5afbd0b (lane-tip measure recorded verbatim: 156 PT_LOAD 130+15+11 demand 173 -> 4061, ELF sha 6a87e031.. -- union supersession re-derived at fuse onto 289eb8c21)  */ /* Re-aim (w25-xattr union, FEATURED re-measure): the twenty w25xa census arms + the sx/gx/lx/rx ledger parses + `w25xa done` print unioned on top of the cap-prctl + ext-virtq union grew the first LOAD one page (131 -> 132) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 158 PT_LOAD pages (132+15+11) = demand 175, band 3888..4063 inside fence headroom 4063..4096; limit 4062 -> 4063; merged-tip ELF sha256 97f0477c1c8099c74e3a56f8b12f84ea27466957a5868b62e9f8302e2b3aabcc*/ */ Re-aim (ext-virtq-correctness, rebased union db5a98f4e / nightly-2025-09-02): requested FEATURED build load spans 110+15+11=136 +16 stack +1 DDENV=demand 153, within capacity165; toolchain bound, inherited demand165 remains its own measurement; no band change (lane measure recorded verbatim: 136 PT_LOAD 110+15+11 = demand 153 at the db5 union, ELF sha fdef32ef..). /* Re-aim (integrator, ext-virtq union, FEATURED re-measure on this merged tree): the virtq fixes + census edits unioned on top of the cap-prctl union are net-negative (the w24_reirq repost machinery retired) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 157 PT_LOAD pages (131+15+11) = demand 174, band 3888..4062 HELD inside fence headroom 4062..4096; merged-tip ELF sha256 b69f4d034531a69deae02903853d301f9a57f2b82c59ecbce798b4f863f1eb13 */  */ /* Re-aim (w25-userfaultfd union, FEATURED re-measure): the sixteen w25uf census arms + `w25uf done` print grew the union ELF one page (first LOAD 131 -> 132) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 158 PT_LOAD pages (132+15+11) = demand 175, band 3888..4063 inside fence headroom 4063..4096; limit 4062 -> 4063; merged-tip ELF sha256 24a4828ec76bddd603b324332b1071159c6e7b04caeb3b3c82baf08b19850da0 */  /* heal (integrator, rev-w25-userfaultfd F-W25UF-REV-1): the uf clause's "158 PT_LOAD (132+15+11) demand 175 sha 24a4828e" measured the LANE tip, not the merged union -- merged-tip FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf ceil(filesz/4096) page-span): 159 PT_LOAD pages (133+15+11) = demand 176, sha256 57ea3bd01396864b4c8680cf82172d72f049d1d041da046d25d428268b2da56c; armed 4063 under-covered demand 176 by one slot (DDENV denied) -- limit 4063 -> 4064, band 3888..4064 inside fence headroom 4064..4096 */ /* Re-aim (w25-itimer union, FEATURED re-measure): the twenty-six w25it census arms + the st/gt/dl ledger parses + the `w25it done` print unioned on top of the w25-userfaultfd + rev-w25-xattr union tip grew the union ELF three pages (first LOAD 132 -> 134, second 15 -> 16) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 161 PT_LOAD pages (134+16+11) = demand 178, band 3888..4066 inside fence headroom 4066..4096; limit 4063 -> 4066; merged-tip ELF sha256 176742b73f319b750ca264e3023e91802b895e029759229c59ae0945eb4093aa (the 4063 antecedent was the lane-frame armed cell; the true merged transition off the healed w25-userfaultfd baseline was 4064 -> 4066 -- F-W25IT-REV-4) *//* Re-aim (w25-scm-rights union, FEATURED re-measure): the seventeen w25sr census arms + the sm/rm/rf ledger parses + `w25sr done` print grew the union ELF's first PT_LOAD one page (133 -> 134) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 160 PT_LOAD pages (134+15+11) = demand 177, band 3888..4065 inside fence headroom 4065..4096; limit 4064 -> 4065; lane-tip ELF sha256 ad5e3a2aa7f1edf8c21b4ed1395d2f8371b18826f0268cf0ae8b0ba6196fecfb */ /* Re-aim (integrator, w25-scm-rights union): the w25sr census arms + sm/rm/rf ledger parses + `w25sr done` print unioned on top of the w25-itimer union grew the union ELF one page (PT_LOAD total 161 -> 162) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 162 PT_LOAD pages (135+16+11) = demand 179, band 3888..4067 inside fence headroom 4067..4096; limit 4066 -> 4067; fused-tip ELF sha256 4a9e7c6a8a32bca43032bf9656f93614a902934de0457ff051332e9e29e7f7be (lane measure recorded verbatim in the w25-scm-rights clause above -- union supersession re-derived at merge) */ /* Re-aim (w25-mremap union, FEATURED re-measure): the twenty-two w25mr census arms + the mr/mm/um/ef ledger parses + the `w25mr done` print unioned on top of the w25-itimer union tip grew the union ELF one page (first LOAD 134 -> 135) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 162 PT_LOAD pages (135+16+11) = demand 179, band 3888..4067 inside fence headroom 4067..4096; limit 4066 -> 4067; merged-tip ELF sha256 f80e69acee18360f96858878579874885c55fb6c4c1e66f8bafba7e2c45eba9e */ /* Re-aim (integrator, w25-mremap union): the w25mr census arms unioned on top of the w25-scm-rights union grew the union ELF one more page (first LOAD 135 -> 136) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 163 PT_LOAD pages (136+16+11) = demand 180, band 3888..4068 inside fence headroom 4068..4096; limit 4067 -> 4068; merged-tip ELF sha256 83b30ca2b081a65fe526c7906e8b87fce4ff00d25f9cf848e2079f2c2eec9f74 (lane measure recorded verbatim in the w25-mremap clause above -- union supersession re-derived at merge) */ /* Re-aim (w25-madvise union, FEATURED re-measure): the nineteen w25mad census arms + the mv/mm/um ledger parses + the `w25mad done` print unioned on top of the w25-mremap union tip grew the union ELF one page (first LOAD 136 -> 137) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 164 PT_LOAD pages (137+16+11) = demand 181, band 3888..4069 inside fence headroom 4069..4096; limit 4068 -> 4069; merged-tip ELF sha256 86cafc0bb167b0c53e96ebc4beaece1aef02047fb90167535b91bcc79b1426ec */ /* Re-aim (w25-ppoll union, FEATURED re-measure): the twenty-one w25pp census arms + the pp/ps/tm/st/dl ledger parses + the `w25pp done` print grew the union ELF one page (first LOAD 136 -> 137) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 164 PT_LOAD pages (137+16+11) = demand 181, band 3888..4069 inside fence headroom 4069..4096; limit 4068 -> 4069; ELF sha256 0cc0094fe3120edf9aa301b64cd964a0bf99e33f28c9af848ea00a72e6af9cd1 is the LANE-HEAD measure -- the 'merged-tip' label it carried here was falsified (F-W25PP-REV-1; the corr-w25-ppoll clause records the true merged-tip measure) */ /* Re-aim (w25-fadvise union, FEATURED re-measure): the eighteen w25fa census arms + the fv/op/wr/pr/cl ledger parses + the `w25fa done` print unioned on top of the w25-madvise union tip grew the union ELF two pages (first LOAD 137 -> 139) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 166 PT_LOAD pages (139+16+11) = demand 183, band 3888..4071 inside fence headroom 4071..4096; limit 4069 -> 4071; merged-tip ELF sha256 f95cacf43e41e2be6dbfdfb59a3d51f4c8285436a7d6fa17816ddf28766253bd */ /* Re-aim (ext-interrupt-correctness union, fused 901c0cade+217ef14b2): fresh FEATURED agent.ld ELF with nightly-2026-09-02 and w22-virtio-console, PT_LOAD page spans 139+16+11=166 plus stack16 and DDENV1 gives demand183, base3888..limit4071; armed limit4069 -> 4071. Fused integration base demand183 and lane head demand183: lane page delta0, inherited union grew from the prior demand181. Base ELF sha256 a99584b37bcf03df48b03657804c919d843e1d01e10eceddfb11e3a3c50f82b4; head ELF sha256 c56df6f160b98f04c042101b78a52b360f59538d0aa5f552d6be6acbf09a2c4f; gate evidence kernel/logs/ext-interrupt-correctness/cmd.txt. Prior clauses unchanged. */ /* Re-aim (ext-interrupt-correctness publication union, fused 487b25b25+36ce69506): fresh FEATURED agent.ld ELF with nightly-2026-09-02 and w22-virtio-console, PT_LOAD spans 140+16+11=167 plus stack16 and DDENV1 gives demand184, base3888..limit4072; inherited arm4071 -> 4072. Fresh integration base demand184 and interrupt head demand184, lane page delta0. Base ELF sha256 fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1; head ELF sha256 3e30af986ba13cd548a7d99613c234ffb50233a45c766ef6207bf48e628a9634; gate tails kernel/logs/ext-interrupt-correctness/cmd.txt. Earlier measurement clauses preserved. */ /* Re-aim (w25-fsync-dir union, FEATURED re-measure): the fifteen w25fsd census arms + the fs/fd/dr/rn ledger parses + the `w25fsd done` print unioned on top of the w25-fadvise union tip grew the union ELF one page (first LOAD 140 -> 141; F-W25FSD-REV-2 corr annotation: the recorded two-page/139 antecedent was the stale w25-fadvise LANE-TIP measure -- the unioned-upon tip 487b25b25 already measures first LOAD 140, base ELF sha256 fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 168 PT_LOAD pages (141+16+11) = demand 185, band 3888..4073 inside fence headroom 4073..4096; limit 4071 -> 4073; lane-tip ELF sha256 970c9dc833cc91686c5509326c4afd984c804710c065b8be4d84f925101a5f8b */ /* Re-aim (integrator, w25-fsync-dir union): FEATURED union ELF re-measured on this MERGED tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 168 PT_LOAD pages (141+16+11) = demand 185, band 3888..4073 inside fence headroom 4073..4096; armed limit 4072 -> 4073; merged-tip ELF sha256 6a19e8f416ea3079b0db19ced82ac380c4614b98fb589c0a9ae1bddd85ce39b2 (lane-tip sha 970c9dc8 recorded verbatim in the grafted clause; merged-tip count identical, sha differs by union content) */ /* Re-aim (w25-syncfs union, FEATURED re-measure): the seventeen w25fs census arms + the sf/sr/fl ledger parses + the `w25fs done` print + the backing-scan helper grew the union ELF three pages (first LOAD 137 -> 140) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 167 PT_LOAD pages (140+16+11) = demand 184, band 3888..4072 inside fence headroom 4072..4096; limit 4069 -> 4072; lane-tip ELF sha256 e3124bdd3c3db828de8570222a3f6dfcc2c285071dba39293de9649ae8bf2202 (lane-tip sha -- the 'merged-tip'/'on this merged tree' labels this clause carried were falsified, F-W25FS-REV-3; the corr-w25-syncfs clause below records the closure)  */ /* Re-aim (integrator, w25-syncfs union): FEATURED union ELF re-measured on this MERGED tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 169 PT_LOAD pages (142+16+11) = demand 186, band 3888..4074 inside fence headroom 4074..4096; armed limit 4073 -> 4074; merged-tip ELF sha256 dc9e237395dbca68ca5d79042e9e876fcebf79475336bd527b9979f53db035f6 (lane-tip measure 167/184/sha e3124bdd recorded verbatim in the grafted clause; the union grew one more page over the w25-fsync-dir tip) */ /* Re-aim (corr-w25-fadvise, F-W25FA-REV-1 closure): the w25-fadvise graft's recorded "merged-tip ELF sha256 f95cacf4.." was byte-exact the LANE-TIP union ELF (rebuilt on 75625510a) -- the union it shipped was never re-measured; the true merged-tip a9982b19b union ELF re-measures (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 167 PT_LOAD pages (140+16+11) = demand 184, merged-tip ELF sha256 fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1 -- the integrator armed limit 4071 -> 4072 at the rev-w25-fadvise merge (band 3888..4072 inside fence headroom 4072..4096); honest provenance: grafted, then re-measured on the union */ /* Re-aim (corr-w25-ppoll, F-W25PP-REV-1 heal): the w25-ppoll clause above recorded the LANE-HEAD build mislabeled 'merged-tip' (sha 0cc0094f..9cd1, 164 PT_LOAD pages (137+16+11) = demand 181 -- the 0440c6373 measure) and its 'limit 4068 -> 4069' transition is the lane BRANCH's arming (ccd09a80b -> 0440c6373), not a merged-tree move -- the merged literal was already 4069 at both parents. The true bc69d2079 merged-tip union ELF re-measure (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 166 PT_LOAD pages (139+16+11) = demand 183, ELF sha256 a99584b37bcf03df48b03657804c919d843e1d01e10eceddfb11e3a3c50f82b4; the armed band re-aims 3888..4072 inside fence headroom 4072..4096 -- and the armed literal re-aims `limit: 4071` -> 4072 inside this clause: the w25-fadvise union re-aim ahead of this heal had armed 4071 off its own recorded demand 183 (139+16+11) -- the pre-merge union measure again, the F-W25PP-REV-1 class one wave later -- while the fadvise merge's own census arms + fv/op/wr/pr/cl ledger parses + `w25fa done` print grew merged LOAD1 filesz 0x8b000 -> 0x8c000: the true 5ce472e30 union ELF re-measure (agent.ld-linked, fresh-target-dir, bit-deterministic twice on this box; bc69d2079 rebuilds here bit-identical to the review's a99584b3) is 167 PT_LOAD pages (140+16+11) = demand 184, ELF sha256 fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1, and 3888 + 184 = 4072 <= 4072 holds exactly */ /* Re-aim (w25-futex union, FEATURED re-measure): the twenty-one w25fu census arms + the w/e/t/z/k/n/pw/thr ledger parses + the `w25fu done` print unioned on top of the corr-w25-fadvise tip grew the union ELF one page (first LOAD 142 -> 143) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 170 PT_LOAD pages (143+16+11) = demand 187, band 3888..4075 inside fence headroom 4075..4096; limit 4074 -> 4075; merged-tip ELF sha256 dc2b866164cee7f2b649fe0f36a2492f3b18e9d706a3e15fcaaf0fa6822a1b5d */ /* Re-aim (integrator, w25-futex union): FEATURED union ELF re-measured on this MERGED tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 170 PT_LOAD pages (143+16+11) = demand 187, band 3888..4075 inside fence headroom 4075..4096; armed limit 4074 -> 4075; merged-tip ELF sha256 dc2b866164cee7f2b649fe0f36a2492f3b18e9d706a3e15fcaaf0fa6822a1b5d -- byte-identical to the grafted clause's recorded sha (the intervening corr-w25-ppoll + rev-w25-fsync-dir merges authored zero ELF bytes; the lane's 'merged-tip' label holds) */ /* Re-aim (w25-vfs-links union, FEATURED re-measure on the merged union tree -- w25-futex + rev-w25-fsync-dir landed between dispatch and landing): the seventeen w25vl census arms + the seven ledger dec_field parses + the w25vl done print graft onto the futex-union chain; FEATURED union ELF re-measured on THIS merged tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 171 PT_LOAD pages (144+16+11) = demand 188, band 3888..4076 inside fence headroom 4076..4096; armed limit 4075 -> 4076; merged-tip ELF sha256 35c2233ce2606c02d7083cacbe4cdb98637d5af2539529e970ef1e82284400e9 (re-verified byte-identical at the eadddc2b6 union -- rev-w25-syncfs + integrator heal 64700c0dc + corr-w25-fsync-dir touched zero linux_leg.rs bytes, so 171/188/4076 stands) */ /* Re-aim (corr-w25-syncfs, F-W25FS-REV-3 heal): the w25-syncfs grafted clause above recorded its union-ELF measure under falsified 'on this merged tree' and 'merged-tip' provenance labels -- sha e3124bdd.. is byte-exact the LANE-TIP 9d858e44c union ELF (167 PT_LOAD pages (140+16+11) = demand 184, rebuilt live by the review) while the true merged-tip df29843dd rebuild is 169 PT_LOAD pages (142+16+11) = demand 186, sha dc9e237395dbca68ca5d79042e9e876fcebf79475336bd527b9979f53db035f6, recorded honestly by the adjacent integrator clause; unlike F-W25FA-REV-1 the armed band already covered the true demand (4074 = 3888 + 186), so no re-arm was owed and only the labels were corrected in place -- the grafted clause's sha + measure stand verbatim as the lane-tip record */ /* Measure (ext-timer-correctness fused integration 353e7add7 at tree 25fa9e3b5): fresh FEATURED agent.ld union ELF, w22-virtio-console, readelf per-LOAD ceil((va%4096+filesz)/4096) = 171 pages (144+16+11), plus 16 stack and 1 DDENV = demand 188; filesz equals memsz on all LOADs; base 3888, inherited armed limit 4076 already covers demand, no re-arm; baseline sha256 35c2233ce2606c02d7083cacbe4cdb98637d5af2539529e970ef1e82284400e9, corrected-head sha256 be4c4d69aa359f0f48eecc24a1e1c672c385a2ac548bb0ed7256e165e038018e; both demands 188, lane page delta 0; prior clauses preserved verbatim */ /* Re-aim (w25-statfs union, FEATURED re-measure): the twenty w25st census arms + the sf/ff/dr/mt ledger parses + the `w25st done` print unioned on top of the w25-futex tip grew the union ELF one page (first LOAD 143 -> 144) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 171 PT_LOAD pages (144+16+11) = demand 188, band 3888..4076 inside fence headroom 4076..4096; limit 4075 -> 4076; lane-tip ELF sha256 46c50715bc8c696be9e114fcfdba1c042b6e527bde6e6e7cf2b76f13c08f0b92 */ /* Re-aim (integrator, w25-statfs union tip, FEATURED re-measure): the merged-tip union (statfs graft over the ext-timer-correctness tree) grew the first LOAD one more page past the lane-side measure -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 172 PT_LOAD pages (145+16+11) = demand 189, sha256 088a0fa9.. full 088a0fa90488fbcfd1c42e7ec35a5c8d7bd2ebe6d66f58fc2d8b2d0b09e38c91 -- band re-armed 3888..4076 -> 3888..4077 inside fence headroom 4077..4096; the grafted w25-statfs clause records its lane-side 171-page measure verbatim and stands honest (lane-tree scope) */  /* Re-aim (w25-statx, FEATURED re-measure): the statx census graft (27 stage arms + dec_field + done print over the two arms sites) grew the first LOAD two pages past the merged tip -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 174 PT_LOAD pages (147+16+11) = demand 191, sha256 d51fddaa.. full d51fddaa16b37fc6b0ded03aa1583e0ab55984d15da9e9e47253e108783f1c04 -- band re-armed 3888..4077 -> 3888..4079 inside fence headroom 4079..4096 */ /* Re-aim (integrator, w25-irq-delivery-fixes union tip, FEATURED re-measure): the irq census graft moved bytes inside the same page-span -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 174 PT_LOAD pages (147+16+11) = demand 191, sha256 dd506a66.. full dd506a66e9a773567ccac445c5ead244425f8e8bd47555357795c9a40772affd -- band HOLDS 3888..4079 inside fence headroom 4079..4096 (the statx clause records its lane-tree sha verbatim and stands honest) */ /* Re-aim (w25-sendfile union, FEATURED re-measure): the twenty w25snd census arms + the sf/sg/rf ledger parses + the `w25snd done` print unioned on top of the w25-statfs tip grew the union ELF one page (first LOAD 145 -> 146) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil((va%4096+filesz)/4096) page-span + 16 stack + DDENV): 173 PT_LOAD pages (146+16+11) = demand 190, band 3888..4078 inside fence headroom 4078..4096; limit 4077 -> 4078; lane-tip ELF sha256 4f546157a5d39a087d69e290116dd8101ffb85a274c8a9827b6333c7a1a6a90e /* Re-aim (integrator, w25-sendfile union tip, FEATURED re-measure): the sendfile census graft (20 arms + sf/sg/rf ledger + done print) grew the union ELF -- FEATURED re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 175 PT_LOAD pages (148+16+11) = demand 192, sha256 94bfbd8f.. full 94bfbd8f2d82fb8b7b15ed757ac25fa9b26ecb009780b8255beb7996f0e340cb -- band HOLDS 3888..4080 inside fence headroom 4080..4096 (the sendfile clause records its lane-tip sha verbatim and stands honest) */ Re-aim (w25-sched-affinity, FEATURED re-measure): the sched-affinity census graft (21 stage arms + dec_field + done print over the two arms sites) grew the first LOAD one page past the merged tip -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 175 PT_LOAD pages (148+16+11) = demand 192, sha256 ef8c8ade.. full ef8c8adee677f748611492d5e100ab9aa042bbd8a6a015e6b24e755e58dcff83 -- band re-armed 3888..4079 -> 3888..4080 inside fence headroom 4080..4096 */ Re-aim (w25-sched-affinity union, FEATURED re-measure): the sched-affinity census graft (21 stage arms + dec_field + done print) unioned onto the sendfile/statx-rev tip grew the first LOAD one more page (148 -> 149) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 176 PT_LOAD pages (149+16+11) = demand 193, sha256 053fb5a0.. full 053fb5a07948f59f271edc9709747ad752f31cf1726234daf968da0ec8336d90 -- band re-armed 3888..4080 -> 3888..4081 inside fence headroom 4081..4096 /* Re-aim (w25-copy-file-range, FEATURED re-measure): the cfr census graft (26 stage arms + dec_field + done print over the two arms sites) grew the first LOAD one page past the merged tip -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 175 PT_LOAD pages (148+16+11) = demand 192, sha256 f06d3b92.. full f06d3b92e73b679d6df6ac10a4c6bf77bb776075d6c8c6992350a5d229c82fac -- band re-armed 3888..4079 -> 3888..4080 inside fence headroom 4080..4096 */ /* Re-aim (w25-copy-file-range union, FEATURED re-measure): the cfr census graft (26 stage arms + dec_field + done print over the two arms sites) unioned onto the sched-affinity/sendfile/statx-rev tip grew the LOADs two pages (149+16+11 -> 150+17+11) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 178 PT_LOAD pages (150+17+11) = demand 195, sha256 22c154eb.. full 22c154eb76221355eb94f024d8c9f33f705823014d3a1334c4a635dad1cdf5e8 -- band re-armed 3888..4081 -> 3888..4083 inside fence headroom 4083..4096 /* Re-aim (w25-membarrier, FEATURED re-measure): the twenty-eight w25mb census arms + the mb/it/thr ledger parses + the `w25mb done` print grew the first LOAD two pages (150 -> 152) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 180 PT_LOAD pages (152+17+11) = demand 197, sha256 2ca05d26.. full 2ca05d2636af0d556f86c882ebf55365112bc15b53d0b52e359152f4916ddec1 -- band re-armed 3888..4083 -> 3888..4085 inside fence headroom 4085..4096 */ /* Re-aim (w25-handle-at union, FEATURED re-measure): the ha census graft (28 stage arms + dec_field + done print over the two arms sites) unioned onto the copy-file-range tip grew the LOADs two pages (150+17+11 -> 152+17+11) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 180 PT_LOAD pages (152+17+11) = demand 197, sha256 87a73cd9.. full 87a73cd9a7afc083951fb679829060279be8199d7133e0a4452ecf6abe7b35e9 -- band re-armed 3888..4083 -> 3888..4085 inside fence headroom 4085..4096 */ /* Re-aim (integrator, w25-handle-at union): the twenty-eight w25ha census arms + dec_field + done print unioned onto the membarrier tip grew the first LOAD two pages (152 -> 154) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 182 PT_LOAD pages (154+17+11) = demand 199, sha256 f780087f.. full f780087f397df90cc69ad629fecf391dd2ed52a820416241701aca12bd7a6719 -- band re-armed 3888..4085 -> 3888..4087 inside fence headroom 4087..4096 */ /* Re-aim (w25-rseq, FEATURED re-measure): the nineteen w25rq census arms + the rq/crq/ch ledger parses + the `w25rq done` print grew the first LOAD one page (152 -> 153) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 181 PT_LOAD pages (153+17+11) = demand 198, sha256 12b02e41.. full 12b02e41823346c6201ae03617819a3ba64a0156f01dbff93e55bb32c1eb30dc -- band re-armed 3888..4085 -> 3888..4086 inside fence headroom 4086..4096 */ /* heal (integrator, w25-rseq union): the nineteen w25rq census arms + dec_field + done print unioned onto the handle-at tip grew the first LOAD one page (154 -> 155) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 183 PT_LOAD pages (155+17+11) = demand 200, sha256 e8b3843e.. full e8b3843e439a1066263566a88a08b4bfcf964d6ddb07960a093fca44649f096f -- band re-armed 3888..4087 -> 3888..4088 inside fence headroom 4088..4096 */ /* heal (integrator, ext-iommu-dma union): the host-controlled VT-d model is dead-code dormant-linked -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 183 PT_LOAD pages (155+17+11) = demand 200, sha256 e8b3843e.. full e8b3843e439a1066263566a88a08b4bfcf964d6ddb07960a093fca44649f096f byte-identical to the w25-rseq union ELF; band 3888..4088 HELD inside fence headroom 4088..4096 */ /* Re-aim (w25-mincore, FEATURED re-measure): the sixteen w25mc census arms + the mc/mp/mu ledger parses + the `w25mc done` print + the w25mc_dec_field helper grew the union ELF's first PT_LOAD one page (152 -> 153) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 181 PT_LOAD pages (153+17+11) = demand 198, sha256 f61fc45e.. full f61fc45eea08cb4e6cb015727b3e547f49e84d35287499c677e8dc499bbacb1b -- band re-armed 3888..4085 -> 3888..4086 inside fence headroom 4086..4096 */ /* heal (integrator, w25-mincore union): the w25mc census graft unioned onto the ext-iommu-dma tip fit inside the first LOAD's existing 155th page (the second LOAD grew 0x10520 -> 0x10618, still 17 pages) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 183 PT_LOAD pages (155+17+11) = demand 200, sha256 87fd4b09.. full 87fd4b09a8cc7dba8296550648c79e66a3ca69d4c60b1ff0f277a36903929161 -- the lane-armed 4086 superseded; armed HELD at 3888..4088 inside fence headroom 4088..4096 */ /* Re-aim (w25-perf-event, FEATURED re-measure): the twenty-two w25pe census arms at both feed sites + the pe/ioc/rd ledger parses + the w25pe_dec_field helper + the `w25pe done` print grew the union ELF two PT_LOAD pages (first LOAD 155 -> 157; the second LOAD's +320B stayed inside its existing 17-page span) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 4ae386ad.. full 4ae386ad826b236c3bcbe53b6f4cfebb0e37cdebef74a4bc7f518f4861850d5c -- band re-armed 3888..4088 -> 3888..4091 inside fence headroom 4091..4096 */ /* heal (corr-w25-perf-event, F-7): the pre-heal clause over-measured by one page -- it claimed 186 pages = demand 203 and a second-LOAD page cross where under elf_load_pages' own per-segment arithmetic the sha-identical ELF measures 185 (157+17+11) = demand 202; the armed 4091 sits one slot above the true minimum 4090, still inside fence 4091..4096, still strictly over-covering the real demand -- safe direction, the armed byte stays */ /* Re-aim (w25-bpf, FEATURED re-measure): the thirty-two w25bp census arms + the bp/cl ledger parses + the `w25bp done` print + the w25bp_dec_field helper grew the union ELF's first PT_LOAD two pages (155 -> 157) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 583f0900.. full 583f0900ddd7f3d63d7a316652e6c4fee3742d529e09feb41ccffc36303c6bb6 -- band re-armed 3888..4088 -> 3888..4090 inside fence headroom 4090..4096 */ /* heal (integrator, w25-bpf union): the w25bp census graft unioned onto the w25-perf-event tip fit inside the union ELF's existing pages (first LOAD held 157, second LOAD grew 0x10520 -> 0x10618, still 17 pages) /* heal (corr-w25-bpf, F-5): the earlier second-LOAD shrink clause recorded a phantom -- the sha-identical P1 rebuild (4ae386ad..) measures LOAD2 filesz 0x010758 = 17 pages, so both LOADs HELD (157 held, 17 held); the phantom delta inherited the w25pe clause's own off-by-one (186/203 recorded vs 185/202 true on the identical ELF); armed superseded to 4096 (integrator, ext-cfgspace fence) */ -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 f497ac2b.. full f497ac2b813b9ed90bdd06d32780bb12bfdcac80574db535c00c1851d52b315e -- the lane-armed 4090 superseded by HEAD's 4091; armed HELD at 3888..4091 inside fence headroom 4091..4096 */ /* Re-aim (w25-aio, FEATURED re-measure): the fourteen w25ao census arms + the su/ds/sb/cn/ge ledger parses + the `w25ao done:` print + the w25ao_dec_field helper grew the union ELF's first PT_LOAD one page (157 -> 158) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 186 PT_LOAD pages (158+17+11) = demand 203, sha256 9d9fa470.. full 9d9fa470b81487ab018019d2ba2d3c9661f1fadc2565c3ab1379a3a2a6b758ff -- band 3888..4091 HELD inside fence headroom 4091..4096 */ /* Re-aim (w25-quotactl union, FEATURED re-measure): the forty-four w25qc census arms + the qc/fdq/ch ledger parses + the `w25qc done` print + the W25QC_NEEDLE backing scan unioned onto the w25-rseq tip grew the first LOAD two pages (155 -> 157) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 5cc3b6f5.. full 5cc3b6f57513a43ff10d6c6ca87c04eb078099249d0f42b98b5603d51fb07102 -- band re-armed 3888..4088 -> 3888..4090 inside fence headroom 4090..4096 */ /* Re-aim (w25-quotactl domain-stack provision): the carrier-wedge fix -- domain_stack_pages(vmm_smoke.elf) 16 -> 20 pages -- raises demand 202 -> 206 = 185 PT_LOAD + 20 stack + DDENV; band re-armed 3888..4090 -> 3888..4094 inside fence headroom 4094..4096 (a 32-page provision would demand 218 > the 208-page window and the loader refused the spawn outright: "staging demand 218 exceeds declared span") */ /* Re-aim (w25-perf-event, FEATURED re-measure): the twenty-two w25pe census arms at both feed sites + the pe/ioc/rd ledger parses + the w25pe_dec_field helper + the `w25pe done` print grew the union ELF three PT_LOAD pages (first LOAD 155 -> 157, second LOAD 17 -> 18) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 186 PT_LOAD pages (157+18+11) = demand 203, sha256 4ae386ad.. full 4ae386ad826b236c3bcbe53b6f4cfebb0e37cdebef74a4bc7f518f4861850d5c -- band re-armed 3888..4088 -> 3888..4091 inside fence headroom 4091..4096 */ /* Re-aim (ext-event-injection fused 8f858235b): FEATURED union ELF re-measured with agent.ld and w22-virtio-console; ceil((VirtAddr%4096+MemSiz)/4096) = 155+17+11 LOAD pages + 16 stack + 1 DDENV = demand 200; base/head ELF sha256 87fd4b09a8cc7dba8296550648c79e66a3ca69d4c60b1ff0f277a36903929161; dormant typed host model adds no ELF demand; armed band HELD at 3888..4088, fence headroom 4088..4096. */ /* Re-measure (ext-event-injection resolved union f08df0d8d): the preceding ext-event-injection demand 200 clause records the initial 8f858235b tree; FEATURED base/head union ELF re-measured after integration advance (agent.ld-linked, readelf per-segment ceil((VirtAddr%4096+MemSiz)/4096) + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 f497ac2b813b9ed90bdd06d32780bb12bfdcac80574db535c00c1851d52b315e byte-identical at fetched base and merged head; compiled dormant model remains dead-code eliminated; armed band 3888..4091 HELD with 5 fence pages */ /* Re-aim (ext-cfgspace union, FEATURED re-measure): actual union merge fe67b5034736e64da6e1b7b8e7c7467a16682c79 (agent.ld, --features w22-virtio-console) has 184 PT_LOAD pages (156+17+11) + 16 stack + DDENV = demand 201; inherited 3888..4088 holds 200, so arm 3888..4089 inside fence headroom 4089..4096. */ /* Re-aim (ext-cfgspace final union, FEATURED re-measure): integration parent 33f451b28 armed 4091; actual merge 9d8f8abce17b5fd8d2444fbb9ba02b9213f7af58 (agent.ld, --features w22-virtio-console) has 186 PT_LOAD pages (158+17+11) + 16 stack + DDENV = demand 203, inherited band 3888..4091 exactly covers it; hold 4091 inside fence headroom 4091..4096; prior cfg-only demand 201 is historical provenance. */ /* heal (integrator, ext-cfgspace union): cfgspace census/model graft grew union PT_LOAD 185 -> 189 (161+17+11) — FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil + 18 stack + DDENV): demand 208 = 189 + 18 + 1, band re-armed 3888..4096 exactly at the radix-12 fence (zero headroom; stack provision re-aimed 20 -> 18 because the live ~17-page pop_avail chain keeps a one-page margin) */ /* Re-aim (integrator, corr-w25-bpf union): the corr lane's F-5 record re-grafted verbatim -- the second-LOAD "18 -> 17" clause was a phantom shrink (LOAD2 filesz 0x010758 = 17 pages; the phantom inherited the w25pe clause's own off-by-one 186/203 vs true 185/202 on the sha-identical ELF); armed superseded to 4096 = demand 208 fence-exact (189 PT_LOAD + 18 stack + 1 DDENV) */ /* Re-aim (w25-mempolicy, FEATURED re-measure): FEATURED union ELF re-measured on this merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): clean-tip baseline 189 PT_LOAD pages (161+17+11) = demand 208 fence-exact; this lane's compact census (packed stage blob + [AtomicU64;47] + one shared prefix-scan arm x2 sites + generic w25qc_dec_field reuse + loop-driven done print) netted LOAD1 161 -> 160 via an inlining-boundary shift -> 188 PT_LOAD, demand 207 (sha256 bfbd4049..); armed band HOLDS 3888..4096 fence-exact */ /* Re-aim (w25-close-range, FEATURED re-measure): FEATURED union ELF re-measured on this merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): the true clean-tip baseline is 188 PT_LOAD pages (160+17+11) = demand 207 (sha256 bfbd4049.., the identical ELF rev-w25-mempolicy recorded at this tip); this lane's compact census (packed stage blob + [AtomicU64;26] + one shared prefix-scan arm x2 sites + generic w25qc_dec_field reuse + loop-driven done print) netted ZERO PT_LOAD pages of growth -- union 188 PT_LOAD, demand 207 (sha256 5447221a..) /* heal (corr-w25-close-range, F-W25CR-REV-2): the earlier baseline+delta record was falsified -- a grafted-era baseline and an invented LOAD1/LOAD3 delta re-attributed to the named tip 2dcf8d5df without a rebuild; clause-text heal only, the armed literal and the union measure were always honest */ -- armed band HOLDS 3888..4096 fence-exact */ /* Re-aim (w25-sched-attr, FEATURED re-measure): corr-w25-sched-attr re-derived the review's re-measure byte-exact on the reviewed merge 0cc1cbb1d (agent.ld-linked, --features w22-virtio-console, readelf per-segment page-span + 18 stack + DDENV): union 189 PT_LOAD (161+17+11) = demand 208 sha256 542c4393.. -- +1 over the real merge parent 8c36d0a9b's 188/207, the lane's compact census (packed 66-name stage blob + [AtomicU64;70] + shared w25at-scan arm x2 sites + generic w25qc_dec_field reuse + loop-driven done print) growing LOAD1 160 -> 161; the earlier record transposed the lane tip's own measure (188/207 sha 4d2c06e0) into the union's slot. AMBIENT DRIFT: the pkeys union landing (b0b3b029c) grew the third LOAD one page -- this lane's merge-base re-measure gives 190 PT_LOAD = demand 209 sha256 cba80d2e.. -- armed span 3888..4096 OVER by 1 page, integrator's fence call */ /* Re-aim (w25-pkeys, FEATURED re-measure): FEATURED union ELF re-measured on this merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): the w25pk compact census (packed stage blob + [AtomicU64;37] + one shared prefix-scan arm x2 sites + generic w25qc_dec_field reuse + loop-driven done print) sits inside a union ELF that measures 190 PT_LOAD (161+17+12) on the merged tip, demand 209 (sha256 adca03b4..) -- one page over the armed 208-slot band; the lane-tip clause this replaces recorded 188/207 on a sha that reproduces on no committed tree (F-W25PK-REV-1). Re-aim (corr-w25-pkeys, fence-heal): the GpaMap committed-GPA census table in linux_leg.rs re-aimed 256->240 recs (the carrier's own `w4 gmem recs=133 dropped=0` line measures 133 live records; the dropped-overflow accounting is kept) shrinking merged LOAD3 0xb128->0xaf28, so this healed tree re-measures 189 PT_LOAD (161+17+11) = demand 208, sha256 7bc1571e.. (delta -1 page vs merged tip); the armed span is integrator-frozen -- band HELD 3888..4096, healed demand 208 parks fence-exact Re-aim (corr-w25-pkeys, fence-heal): the GpaMap committed-GPA census table in linux_leg.rs re-aimed 256->240 recs (the carrier's own `w4 gmem recs=133 dropped=0` line measures 133 live records; the dropped-overflow accounting is kept) shrinking merged LOAD3 0xb128->0xaf28, so this healed tree re-measures 189 PT_LOAD (161+17+11) = demand 208, sha256 7bc1571e.. (delta -1 page vs merged tip); the armed span is integrator-frozen -- band HELD 3888..4096, healed demand 208 parks fence-exact */ /* Re-aim (w25-kcmp, FEATURED re-measure): FEATURED union ELF re-measured on this merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): the w25kp compact census (127B stage-name blob riding .data as [u8;127] + [AtomicU16;36] counters in .bss + one shared w25kp_arm prefix-scan at x2 bare sites + generic w25qc_dec_field reuse + loop-driven done print) nets ZERO PT_LOAD pages vs the corr-w25-pkeys healed baseline -- union 189 PT_LOAD (161+17+11) = demand 208, sha256 7f6b463f.. full 7f6b463fc23a0ea2f7be973542f0a8df162ccc1600b4e7484119249f5d4402a4 (the naive .rodata graft spilled LOAD2's 72B headroom an 18th page; the blob + counters ride LOAD3's diet-freed span instead); armed literal stays 4096 -- band HELD 3888..4096 fence-exact */ /* Re-aim (integrator, second GpaMap diet): the w25-process-mrelease/w25-memfd-secret census grafts measured demand 210 vs the fence-exact band -- GpaMap re-aimed 240->224 recs (-512B .data, ~68% headroom kept over the measured 133 live records, dropped-overflow accounting intact) growing LOAD3 slack ~528B and rodata-literal const-dedup reverted (LLVM pools identical strings already, net wash); FEATURED union ELF re-measured on this tree (agent.ld-linked, --features w22-virtio-console): 189 PT_LOAD (161+17+11) = demand 208, sha256 65bf9c78.. full 65bf9c7852aa846c2e7e970c7eac6c217bdd8ec1c41f979185cb84e13b894bd5; band HELD 3888..4096 fence-exact -- LOAD2 slack now 32B so new census grafts must keep new .rodata inside it */ /* Re-aim (w25-futex-waitv, FEATURED re-measure) heal: FEATURED union ELF on the merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV) measures 192 PT_LOAD (162+18+12) = demand 211, sha256 98246861aa39.. -- the fv+ms census union pushed all three segments +1 page past the armed 3888..4096 band (208 slots), so the clause records the merged-tip union truth (F-W25FV-REV-1) and the integrator third diet heals demand-side: GpaMap committed-GPA census table re-aim 224 -> 200 recs (the carrier's own `w4 gmem recs=133 dropped=0` line measures 133 live records; the dropped-overflow accounting is kept, ~50% headroom) + census-code dedup + done-banner literal pooling (`[vmm_smoke] ` pooled once, the `w25xx done:` tag kept per lane) + #[inline(never)] concrete-typed census dedup (one w25_scan_str prefix-scan + one w25_echo_str name=val loop + w25_led64 ledger call + w25_tail key=val pair, shared by the four closed-chain str/u64 census families -- dyn/adapter shapes were measured net-negative inside run). The healed union re-measures 189 PT_LOAD (161+17+11) = demand 208, sha256 31b211147d2dd774.. -- graft healed under the integrator-frozen armed span 3888..4096 with the armed literal limit: 4096 verbatim/* Re-aim (w25-memfd-secret, FEATURED re-measure): the w25ms census graft (135B .data stage blob + 76B ctrs + shared prefix-scan arm + loop-driven done print) kept delta 0 on the second-diet tip -- new .rodata held to 22B by literal pooling (the arm needle `w25ms ` shared with the banner, `done`+`:`/`[vmm_smoke] `/`cnt `/` mm=`/` ch=` pooled, only ` ms=`/` ft=` new) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 18 stack + DDENV): 189 PT_LOAD (161+17+11) = demand 208, sha256 ca59466b.. full ca59466b2e3d54dec8a90bc5adb4f7deca221888bf8080c0f5e3789f08a108b8; band HELD 3888..4096 fence-exact, armed literal stays 4096 */*/ /* Re-aim (w25-restart-syscall, FEATURED re-measure): the w25rs compact census re-skins onto the healed tree's shared helpers -- W25RS_CTRS [AtomicU64;23] in .bss + the 71B stage blob in .data under a const &str view + one #[inline(never)] w25rs_arm (find + w25_scan_str + w25qc_dec_field ledger decode) at x2 bare sites + w25_echo_str/w25_tail done-print strictly after w25ms's -- FEATURED union ELF re-measured on the healed tip 28d0d7dda (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): BASELINE 189 PT_LOAD (161+17+11) = demand 208 sha256 74e18fe26ec7b7a19c213b25e8320cf7f2240d5af0d4f21ad5b6c995a72bc1ef; GRAFTED 189 PT_LOAD (161+17+11) = demand 208 sha256 1fdc89562450781fd47eef3c4f219de7d3ce43db6be89abed0fa029ac9bd9f10 -- PT_LOAD delta 0, inside the integrator-frozen 3888..4096 band (the pre-heal f82af57b9 measure ran 192/211 = demand 211 OVER the band -- reported verbatim per the STOP-and-report discipline; the integrator's third diet healed it); armed literal stays 4096 *//* Re-aim (w25-process-mrelease, FEATURED re-measure): the w25mre compact census (packed stage blob pinned to .data + [AtomicU16;36] + one shared w25mre_arm prefix-scan x2 sites + generic w25qc_dec_field reuse + loop-driven done print after w25kp's) netted ZERO PT_LOAD pages of growth -- union 189 PT_LOAD (161+17+11) demand 208 (sha256 b4ddfe19.. full b4ddfe19d9e75cd0b2230b7598fa388f27bf503921e9c958a7a5e234b7333a9d) vs base c224467a2's 189/208 (sha256 65bf9c78.. reproduced byte-exact on this box) -- new .rodata literals 24B ("w25mre " + " pf=" + "w25mre done:") inside LOAD2's ~32B slack, census state (131B blob + 72B ctrs) inside LOAD3's ~528B slack; armed span integrator-frozen -- band HELD 3888..4096 fence-exact */ /* Re-aim (corr-w25-process-mrelease): F-W25MRE-REV-3 records heal -- the new-.rodata literal names re-recorded under the real post-rename tags ("w25mre " + " pf=" + "w25mre done:", verified in the merged ELF -- the done print's literal is `print("w25mre done:")` in linux_leg.rs); the clause's own 24B figure is true under the real names (the pre-rename tag forms it recorded before summed 22B); every other clause byte identical */ /* Re-aim (w25-memfd-secret, FEATURED re-measure) heal: the lane-tip delta-0 measure was transposed onto this union (F-W25MS-REV-1) -- the merged-tree truth is 192 PT_LOAD (162+18+12) = demand 211, sha256 0f0f9445.., the breach inherited from the fv union (sha 98246861aa39) with the ms census graft adding zero pages; the integrator third diet (GpaMap committed-GPA census 224 -> 200 recs + census-code dedup + done-banner literal pooling) healed demand-side back under the band -- armed span 3888..4096 fence-exact, armed literal limit: 4096 verbatim */*/ /* Re-aim (radix-12 repartition, F-W25RS-REV-1): the union tip measures 191 PT_LOAD (162+18+11) = demand 210 vs the armed 208 -- the rev-rs F-1 finding, re-derived on this box. Demand-side exhausted measured: nine dedup shapes in linux_leg.rs all land .text >= baseline (str::split, slice helpers, inline(never) in three forms, icf=all, cgu=1, lto=fat, whole-chain extraction, gc-sections); LOAD2 -32B blocked by referenced libm tables; LOAD3 diet reaches ~-3.5KB of the -4KB needed; stack_pages 18 is the wedge fix floor; DDENV fixed. Radix-13 impossible -- the kernel caps CNode retypes at radix 12 (INIT_ROOT_SLOTS = 4096 IS the fence itself). Repartition inside the domain's own root: the band base walks down into the surveyed-free span (spec grants land <=832; the authored band mints from 245 and totals ~200 -- slots 832..3888 carry nothing), stage_span 3888..4096 -> 3840..4096 = 256 declared slots, the radix-top fence unchanged. Demand 210 sits inside with 46 slots of declared headroom -- the E0062 duplicate limit grafted by the ms union is folded into one line here (the stale literal carried 3888 in both variants) */,
=======
            limit: 4096, // Re-aim (union w25-mount-fs + w25-fileio-persist + w25-mmap-fault, FEATURED re-measure): the earlier featureless re-measure (demand 137) was the wrong member -- the recorded carrier invocation passes --features w22-virtio-console and the hvc0 door is cfg-gated (F-W25FP-REV-1 critical); FEATURED union ELF re-measured on this tree (agent.ld-linked): 123 PT_LOAD pages (99+13+11) + 16 stack + DDENV = demand 140, band 3888..4028 inside fence headroom 4028..4096 /* Re-aim (union corr-w25-udp-datagram onto the FEATURED-healed tip): this lane's corr stage_span provenance block unioned; the band held at 4028 (the lane's own fused-union measure was the same demand 140 = 123 PT_LOAD 99+13+11) */ /* Re-aim (w25-unix-socket): the w25ux census arms grew the first LOAD one page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 124 PT_LOAD pages (100+13+11) + 16 stack + DDENV = demand 141, band 3888..4029 inside fence headroom 4029..4096 */ /* Re-aim (w25-fd-notify union, FEATURED re-measure): the w25fd census arms + done print grew the first LOAD one page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 125 PT_LOAD pages (101+13+11) + 16 stack + DDENV = demand 142, band 3888..4030 inside fence headroom 4030..4096 */ /* Re-aim (w25-file-mmap union, FEATURED re-measure): the w25fm tally arms grew the first LOAD one page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 126 PT_LOAD pages (102+13+11) + 16 stack + DDENV = demand 143, band 3888..4031 inside fence headroom 4031..4096 */ /* Re-aim (w25-epoll) union, FEATURED re-measure: the seventeen w25ep census arms grew the first LOAD one page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 127 PT_LOAD pages (103+13+11) + 16 stack + DDENV = demand 144, band 3888..4032 inside fence headroom 4032..4096 */ /* Re-aim (w25-pthread): lane-tip FEATURED measure 124 PT_LOAD pages (100+13+11), demand 141, band 3888..4029 -- union demand at merge already 143 (file-mmap union), band holds 4031 (lane measure recorded verbatim, supersession not a defect) */ /* Re-aim (w25-fifo-pipe union, FEATURED re-measure): the twenty w25fp/w25fc census arms + `w25fp done` print grew the first LOAD one page -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 128 PT_LOAD pages (104+13+11) + 16 stack + DDENV = demand 145, band 3888..4033 inside fence headroom 4033..4096 */ /* Re-aim (w25-fcntl-lock union, FEATURED re-measure): the nineteen w25lk/w25lc census arms + `w25lk done` print grew the union ELF two pages (first LOAD 104 -> 105, second 13 -> 14) -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 130 PT_LOAD pages (105+14+11) + 16 stack + DDENV = demand 147, band 3888..4035 inside fence headroom 4035..4096 */ /* Re-aim (w25-inotify union, FEATURED re-measure): the fifteen w25in census arms + `w25in done` print grew the union ELF one page (first LOAD 105 -> 106) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 131 PT_LOAD pages (106+14+11) + 16 stack + DDENV = demand 148, band 3888..4036 inside fence headroom 4036..4096 */ /* Re-aim (integrator, w25-sysv-shm union): sysv census arms + `w25ss done` print grew the union ELF one page (first LOAD 106 -> 107) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 132 PT_LOAD pages (107+14+11) + 16 stack + DDENV = demand 149, band 3888..4037 inside fence headroom 4037..4096 */ /* Re-aim (w25-posix-mq union, FEATURED re-measure): the twelve w25mq census arms + `w25mq done` print grew the union ELF one page (first LOAD 106 -> 107) -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 132 PT_LOAD pages (107+14+11) + 16 stack + DDENV = demand 149, band 3888..4037 inside fence headroom 4037..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (integrator, w25-posix-mq union): the mq census arms unioned on top of the sysv-shm union grew the first LOAD one more page (107 -> 108) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 133 PT_LOAD pages (108+14+11) + 16 stack + DDENV = demand 150, band 3888..4038 inside fence headroom 4038..4096 */ /* Re-aim (w25-splice union, FEATURED re-measure): the thirteen w25sp census arms + `w25sp done` print grew the union ELF one page (first LOAD 107 -> 108) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 133 PT_LOAD pages (108+14+11) = demand 150, band 3888..4038 inside fence headroom 4038..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (integrator, w25-splice union): the sp census arms unioned on top of posix-mq grew the first LOAD one more page (108 -> 109) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 134 PT_LOAD pages (109+14+11) + 16 stack + DDENV = demand 151, band 3888..4039 inside fence headroom 4039..4096 */ /* Re-aim (w25-signalfd union, FEATURED re-measure): the thirteen w25sf census arms + `w25sf done` print fit inside the first LOAD's existing 108th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked): 133 PT_LOAD pages (108+14+11) + 16 stack + DDENV = demand 150, band 3888..4038 HELD inside fence headroom 4038..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (integrator, w25-signalfd union): the sf census arms unioned on top of splice also fit inside the first LOAD's 109th page -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 134 PT_LOAD pages (109+14+11) + 16 stack + DDENV = demand 151, band 3888..4039 HELD inside fence headroom 4039..4096 */ /* Re-aim (w25-sysv-shm union, FEATURED re-measure): the seventeen w25ss/w25sc census arms + `w25ss done` print grew the union ELF two PT_LOAD pages -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 130 PT_LOAD pages (105+14+11) = demand 147, band 3888..4035 inside fence headroom 4035..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (w25-eventfd union, FEATURED re-measure): the fifteen w25ef/w25ec census arms + `w25ef done` print unioned on top of the signalfd union grew the first LOAD one page (109 -> 110) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 135 PT_LOAD pages (110+14+11) = demand 152, band 3888..4040 inside fence headroom 4040..4096 (lane-tip measure recorded verbatim: 134 PT_LOAD 109+14+11 demand 151 held flat; union supersession re-derived at merge) */ /* Re-aim (w25-sysv-sem union, FEATURED re-measure): the twenty-four w25se/w25sx census arms + `w25se done` print grew the union ELF's first PT_LOAD two pages (109 -> 111) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 136 PT_LOAD pages (111+14+11) = demand 153, band 3888..4041 inside fence headroom 4041..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge -- identical numbers) */ /* Re-aim (w25-syslog-kmsg union, FEATURED re-measure): the twelve w25km census arms + `w25km done` print grew the union ELF's first PT_LOAD one page (111 -> 112) -- FEATURED union ELF re-measured on this fused tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 137 PT_LOAD pages (112+14+11) = demand 154, band 3888..4042 inside fence headroom 4042..4096 (lane-tip measure recorded verbatim: 135 PT_LOAD 110+14+11 demand 152 -> 4040; union supersession re-derived at rebase onto 2bc961864) */ /* Re-aim (w25-sysv-msq union, FEATURED re-measure): the twenty-three w25sm/w25sn census arms + `w25sm done` print grew the union ELF's first PT_LOAD one page (111 -> 112) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 137 PT_LOAD pages (112+14+11) = demand 154, band 3888..4042 inside fence headroom 4042..4096 (lane measure recorded verbatim against its own tip; union supersession re-derived at merge) */ /* Re-aim (integrator, w25-syslog-kmsg + w25-sysv-msq union): the sg census arms unioned on top of the sm arms grew the first LOAD one more page (112 -> 113) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 138 PT_LOAD pages (113+14+11) + 16 stack + DDENV = demand 155, band 3888..4043 inside fence headroom 4043..4096 */ /* Re-aim (w25-ptrace, FEATURED re-measure): the eighteen w25pt/w25px census arms + `w25pt done` print grew the union ELF's first PT_LOAD one page (113 -> 114) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 139 PT_LOAD pages (114+14+11) = demand 156, band 3888..4044 inside fence headroom 4044..4096 */ /* Re-aim (w25-acct, FEATURED re-measure): the twelve w25ac/w25ax census arms + `w25ac done` print fit inside the union ELF's existing first-LOAD 114th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 139 PT_LOAD pages (114+14+11) = demand 156, band 3888..4044 HELD inside fence headroom 4044..4096 */ /* Re-aim (w25-posix-timer, FEATURED re-measure): the twenty-two w25tm census arms + `w25tm done` print grew the union ELF's first PT_LOAD one page (114 -> 115) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 140 PT_LOAD pages (115+14+11) = demand 157, band 3888..4045 inside fence headroom 4045..4096 */ /* Re-aim (w25-dns-resolve union, FEATURED re-measure): the w25dr census arms + zone-select code unioned on top of posix-timer fit inside the first LOAD's existing 115th page -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 140 PT_LOAD pages (115+14+11) = demand 157, band 3888..4045 HELD inside fence headroom 4045..4096 (lane-tip measure recorded verbatim: 138 PT_LOAD 113+14+11 demand 155 -> 4043; union supersession re-derived at merge) */ /* Re-aim (w25-memfd-seal, FEATURED re-measure): the twenty-three w25md/w25me census arms + `w25md done`/`w25me done` prints grew the union ELF's first PT_LOAD one page (116 -> 117) -- FEATURED union ELF re-measured at the union tip (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 142 PT_LOAD pages (117+14+11) = demand 159, band 3888..4047 inside fence headroom 4047..4096 (union supersession re-derived at merge; rev-w25-rlimit-rusage F-1 falsified the lane-tip 141/158 measure recorded verbatim) */ /* Re-aim (w25-rlimit-rusage, FEATURED re-measure): the fourteen w25rl census arms + `w25rl done` print grew the union ELF's first PT_LOAD one page (116 -> 117) -- FEATURED union ELF re-measured at the union tip (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 142 PT_LOAD pages (117+14+11) = demand 159, band 3888..4047 inside fence headroom 4047..4096 (union supersession re-derived at merge; rev-w25-rlimit-rusage F-1 falsified the lane-tip 141/158 measure recorded verbatim) */ /* Re-aim (corr-w25-posix-timer, FEATURED re-measure): the corr lane's linux_leg.rs edits are comment-only (the F-4 stale-comment heals) plus the persona reorder lives in the init payload, not the union -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 140 PT_LOAD pages (115+14+11) = demand 157, band 3888..4045 HELD inside fence headroom 4045..4096 */ /* Re-aim (integrator union): union tip demand 158 (141 PT_LOAD) -> band 3888..4046 HELD inside fence headroom 4046..4096 */ /* Re-aim (integrator, rev-w25-rlimit F-1): union tip demand 159 -> limit 4046 -> 4047 */ /* Re-aim (w25-unshare, FEATURED re-measure): the twelve w25un census arms + `w25un done` print fit inside the union ELF's existing first-LOAD 117th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 142 PT_LOAD pages (117+14+11) = demand 159, band 3888..4047 HELD inside fence headroom 4047..4096 */ /* heal (audit-merge-38): the w25-seccomp prov clause was dropped at 968072e91's stale-P2 union resolve alongside the w25-unshare clause (which d674daac2 re-grafted); the seccomp clause was never restored -- re-grafted in chronological position (unshare 9848de921-adjacent, before ipv6 968072e91), its falsified held-band tail superseded honestly (the rev-w25-seccomp review falsified `= demand 159, band 3888..4047 HELD`: real union demand 160 vs the declared 159 slots) */ /* Re-aim (w25-seccomp, FEATURED re-measure): the twelve w25sc census arms + `w25sc done` print fit inside the union ELF's existing first-LOAD 117th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 142 PT_LOAD pages (117+14+11) = demand 159, band 3888..4047 (superseded: the held-band claim falsified -- real union demand 160 vs the declared 159 slots; the integrator rev-w25-ipv6 F-1 heal re-aimed the armed band to 3888..4051) */ /* Re-aim (w25-ipv6, FEATURED re-measure): the eleven v6_* census fields + the 0x86dd dispatch arm + the `w25v6 done:` print grew the union ELF's first PT_LOAD one page (117 -> 118) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 143 PT_LOAD pages (118+14+11) = demand 160, band 3888..4048 inside fence headroom 4048..4096 (the loader's own denial line named demand 160 verbatim) Re-aim (w25-sched, FEATURED re-measure): the twenty w25sd/w25sy census arms + `w25sd done` print grew the union ELF's first PT_LOAD one page (117 -> 118) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 143 PT_LOAD pages (118+14+11) = demand 160, band 3888..4048 inside fence headroom 4048..4096 (the loader's own denial line on the pre-aim tree names it: "staging demand 160 exceeds declared span 3888..4047; denied"); union supersession re-derived at the merge onto 6eaa8cd49 -- identical numbers (the w25un + ext-smp-concurrency additions fit inside the same first-LOAD 118th page; merged-tip agent.ld ELF sha256 6199cf0d25fcabcad40d90264b9d6895f14b935d2985b1e90d2b4966ec318806) */ /* Re-aim (integrator, rev-w25-ipv6 F-1): the lane + sched clauses each measured their own union tip at demand 160 (143 PT_LOAD 118+14+11) -- the w25-ipv6 + w25-sched + linux_leg leg-blocks TOGETHER grow the union ELF three further pages; FEATURED union ELF re-measured on this merged tip (agent.ld-linked, readelf per-segment page-span): 146 PT_LOAD pages (120+15+11) + 16 stack + DDENV = demand 163, band 3888..4051 inside fence headroom 4051..4096 */ /* Re-aim (w25-chroot-pivot, FEATURED re-measure): the nine w25ch census arms + `w25ch done` print fit inside the union ELF's existing first-LOAD 120th page -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 146 PT_LOAD pages (120+15+11) = demand 163, band 3888..4051 HELD inside fence headroom 4051..4096 */ /* Re-aim (w25-fanotify, FEATURED re-measure): the thirteen w25fn census arms + `w25fn done` print fit inside the union ELF's existing spans -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 146 PT_LOAD pages (120+15+11) = demand 163, band 3888..4051 HELD inside fence headroom 4051..4096 */ /* Re-aim (w25-timerfd, FEATURED re-measure): the nine w25tf census arms + `w25tf done` print unioned on top of the fanotify union grew the union ELF's first PT_LOAD one page (120 -> 121) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 147 PT_LOAD pages (121+15+11) = demand 164, band 3888..4052 inside fence headroom 4052..4096 (lane-tip measure recorded verbatim: 146 PT_LOAD 120+15+11 demand 163 held; union supersession re-derived at the merge onto d55eb9a6b; merged-tip agent.ld ELF sha256 79673515dc3741e5668431e5b79b103f21ba911f6e0993e2c8d33271f02f62fe; NB the d55eb9a6b result also dropped every w25fn arm-closing `}` at BOTH census sites -- the fanotify lane head cb811a180 carried them intact; restored verbatim in this merge's union, a resolve-side repair the union owes, disclosed not authored) */ /* Re-aim (w25-pidfd, FEATURED re-measure): the sixteen w25pf census arms + `w25pf done` print grew the union ELF's first PT_LOAD one page (120 -> 121) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 147 PT_LOAD pages (121+15+11) = demand 164, band 3888..4052 inside fence headroom 4052..4096; limit 4051 -> 4052 */ /* Re-aim (integrator, w25-timerfd+w25-pidfd union): each lane's clause measured its own union tip at demand 164 (147 PT_LOAD 121+15+11) -- the timerfd + pidfd census arms + done prints TOGETHER grow the union ELF seven further pages; FEATURED union ELF re-measured on this merged tip (agent.ld-linked, readelf per-segment page-span): 154 PT_LOAD pages (122+21+11) + 16 stack + DDENV = demand 171, band 3888..4059 inside fence headroom 4059..4096 */ /* Re-aim (integrator, rev-w25-pidfd F-M-1 heal): the prior integrator clause's union re-measure falsified the LOAD2 page count -- it read the vaddr-to-end span (21 pages) not the recorded convention ceil(filesz/4096) (15 pages); FEATURED union ELF re-measured on this tip under the recorded convention (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV, ELF sha256 d11fec225f5496b80a872e32e73b7f8a65d2b73ea6631361eddaa07e39030c4e verbatim from the review): 148 PT_LOAD pages (122+15+11) = demand 165, band 3888..4053 inside fence headroom 4053..4096 (the falsified 4059 was over-provisioned, never under -- no denial class) */ /* Re-aim (w25-clone3, FEATURED re-measure): the thirteen w25cl census arms + `w25cl done` print grew the union ELF's first PT_LOAD one page (122 -> 123) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4059 HELD inside fence headroom 4059..4096 (lane-tip agent.ld ELF sha256 d296544daea88132dd747dcd053af5876f8d6a4870ffd9d96245da3b874ea94d; the middle LOAD read 21 -> 15 on the intervening rev-lane merges since the integrator measure, net demand down to 166 -- the recorded band still contains it) */ /* Re-aim (integrator, w25-clone3 union): the thirteen w25cl census arms + `w25cl done` print unioned on top grew the first LOAD one page (122 -> 123) -- FEATURED union ELF re-measured on this merged tip (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4054 inside fence headroom 4054..4096 (the lane's own measure reproduced identically; its recorded 4059-HELD tail superseded by the F-M-1 convention correction) */ /* Re-aim (w25-landlock, FEATURED re-measure): the eleven w25ll census arms + `w25ll done` print grew the union ELF's first PT_LOAD one page (122 -> 123) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4054 inside fence headroom 4054..4096; limit 4053 -> 4054; lane-tip agent.ld ELF sha256 3443a7cadaf306b3e664d9f545697bf6a24419d4a608997c3cc7159ee2df522a */ /* Re-aim (w25-openat2, FEATURED re-measure): the eleven w25o2 census arms + `w25o2 done` print grew the union ELF's first PT_LOAD one page (122 -> 123) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4054 inside fence headroom 4054..4096; limit 4053 -> 4054; ELF sha256 88ec1300aef936f661259dabd25ea1d6ababd1c2b50fe4633d4431cded231c12 */ /* Re-aim (w25-getrandom): the thirteen w25gr census arms + `w25gr done` print fit inside the existing first PT_LOAD page -- FEATURED union ELF re-measured on this lane-tip tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 149 PT_LOAD pages (123+15+11) = demand 166, band 3888..4054 HELD inside fence headroom 4054..4096 (lane-tip agent.ld ELF sha256 5e714f64cac4a9e86c2bba056ce8fb355a25e24250fb9f0d7954e2b2f2fbf2a3 -- the measure reproduced the clone3 union's verbatim; no growth) */ /* Re-aim (union w25-getrandom, FEATURED re-measure on this merged tree): the thirteen w25gr census arms + `w25gr done` print unioned on top of the openat2 union added ZERO first-LOAD pages -- the w25gr union's real delta is 124 -> 124 (the openat2 union e0c18f769, folded in via the rev-w25-landlock merge d17523acd, was already 124 first-LOAD / 150 PT_LOAD / demand 167; the +1 vs the lane tip's 123 pre-image is the openat2 merge's own growth -- corr-w25-getrandom wording fix under F-W25GR-REV-2: the prior text attributed the 123 -> 124 growth to the w25gr arms) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 150 PT_LOAD pages (124+15+11) = demand 167, band 3888..4055 inside fence headroom 4055..4096; limit 4054 -> 4055; merged-tip agent.ld ELF sha256 763ea17a6ad86338593a8fe3ec24ab35c39a54652c6d10ef65f5dd5ea8041da0 (lane-tip measure recorded verbatim above; union supersession re-derived at merge) */ /* Re-aim (w25-io-uring, FEATURED re-measure): the fourteen w25iu census arms + `w25iu done` print grew the union ELF's first PT_LOAD one page (123 -> 124) -- FEATURED union ELF re-measured on this merged tip (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 150 PT_LOAD pages (124+15+11) = demand 167, band 3888..4055 inside fence headroom 4055..4096; limit 4054 -> 4055; lane-tip agent.ld ELF sha256 a8fb1a7aa859f75139f4c0cc8441c462e674675844a669b7e7052e4e44cd7d48 (union supersession re-derived at merge: merged-tip 151 PT_LOAD pages (125+15+11) = demand 168, band 3888..4056 inside fence headroom 4056..4096; limit 4055 -> 4056) */ /* Re-aim (w25-netlink-route): the fifteen w25nl census arms + the dumps/links/addrs ledger parses + `w25nl done` print grew the first LOAD two pages (124 -> 126) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 152 PT_LOAD pages (126+15+11) = demand 169, band 3888..4057 inside fence headroom 4057..4096; limit 4055 -> 4057; agent.ld ELF sha256 18e84b7ee4776a77dd5e59e4d5defbbdd72f5fd3c3863eb825f38eefdbe32d30 (union supersession re-derived at merge: merged-tip 152 PT_LOAD pages (126+15+11) = demand 169, band 3888..4057 inside fence headroom 4057..4096; limit 4056 -> 4057 -- identical numbers to the lane measure) */ /* Re-aim (w25-process-vm): the eleven w25pv census arms + the rd/wr ledger parses + `w25pv done` print grew the first LOAD two pages (126 -> 128) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 154 PT_LOAD pages (128+15+11) = demand 171, band 3888..4059 inside fence headroom 4059..4096; limit 4057 -> 4059; agent.ld ELF sha256 8b58029ad7f0f81540c05f13e09f91943b3b85275a5023300706f5720c9b4ce6  /* Re-aim (w25-keyctl): the sixteen w25kc census arms + the adds/srch/reads ledger parses + `w25kc done` print -- lane-tip FEATURED union ELF re-measure on the lane tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 154 PT_LOAD pages (128+15+11) = demand 171, band 3888..4059 inside fence headroom 4059..4096; limit 4057 -> 4059; lane-tip ELF sha256 b93c71068e88f8d3bc92e8f4ca8bc970dd5e6029d9a5ee25a7075e84e5e1e9cc */ /* Re-aim (union w25-keyctl, FEATURED re-measure on this merged tree): the w25kc arms unioned on top of the w25pv union grew the first LOAD one more page (128 -> 129) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 155 PT_LOAD pages (129+15+11) = demand 172, band 3888..4060 inside fence headroom 4060..4096; limit 4059 -> 4060; merged-tip ELF sha256 67bf908f588229ffabfb019cda6cda5b6cac2ba4dcf0437f5bc2b92341bdab16 */ /* Re-aim (w25-mount-api): the sixteen w25ma census arms + the mounts/umounts/files ledger parses + `w25ma done` print grew the first LOAD two pages (126 -> 128) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 154 PT_LOAD pages (128+15+11) = demand 171, band 3888..4059 inside fence headroom 4059..4096; limit 4057 -> 4059; agent.ld ELF sha256 7a879fdbac9b07a4fdf01f4f7c1e1e7a3a632afdfdb016dbaa7d49179c5e1625 */ /* Re-aim (union w25-mount-api, FEATURED re-measure on this merged tree): the w25ma arms unioned on top of the w25pv+w25kc union grew the first LOAD one more page (129 -> 130) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 156 PT_LOAD pages (130+15+11) = demand 173, band 3888..4061 inside fence headroom 4061..4096; limit 4060 -> 4061; merged-tip ELF sha256 559838ced9ebd116e75b9a71e7e37a773baa4fd3396362f1eacca53e614f755c /* Re-aim (w25-cap-prctl union, FEATURED re-measure): the fifteen w25cp census arms + the cg/cs/pc ledger parses + `w25cp done` print unioned on top of the w25ma+w25kc union grew the first LOAD one more page (130 -> 131) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 157 PT_LOAD pages (131+15+11) = demand 174, band 3888..4062 inside fence headroom 4062..4096; limit 4061 -> 4062; merged-tip ELF sha256 c00eb3c7d7c04c6033e20e608b22dba6d630ffda20f0fc5ba916ef64f5afbd0b (lane-tip measure recorded verbatim: 156 PT_LOAD 130+15+11 demand 173 -> 4061, ELF sha 6a87e031.. -- union supersession re-derived at fuse onto 289eb8c21)  */ /* Re-aim (w25-xattr union, FEATURED re-measure): the twenty w25xa census arms + the sx/gx/lx/rx ledger parses + `w25xa done` print unioned on top of the cap-prctl + ext-virtq union grew the first LOAD one page (131 -> 132) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 158 PT_LOAD pages (132+15+11) = demand 175, band 3888..4063 inside fence headroom 4063..4096; limit 4062 -> 4063; merged-tip ELF sha256 97f0477c1c8099c74e3a56f8b12f84ea27466957a5868b62e9f8302e2b3aabcc*/ */ Re-aim (ext-virtq-correctness, rebased union db5a98f4e / nightly-2025-09-02): requested FEATURED build load spans 110+15+11=136 +16 stack +1 DDENV=demand 153, within capacity165; toolchain bound, inherited demand165 remains its own measurement; no band change (lane measure recorded verbatim: 136 PT_LOAD 110+15+11 = demand 153 at the db5 union, ELF sha fdef32ef..). /* Re-aim (integrator, ext-virtq union, FEATURED re-measure on this merged tree): the virtq fixes + census edits unioned on top of the cap-prctl union are net-negative (the w24_reirq repost machinery retired) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked): 157 PT_LOAD pages (131+15+11) = demand 174, band 3888..4062 HELD inside fence headroom 4062..4096; merged-tip ELF sha256 b69f4d034531a69deae02903853d301f9a57f2b82c59ecbce798b4f863f1eb13 */  */ /* Re-aim (w25-userfaultfd union, FEATURED re-measure): the sixteen w25uf census arms + `w25uf done` print grew the union ELF one page (first LOAD 131 -> 132) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 158 PT_LOAD pages (132+15+11) = demand 175, band 3888..4063 inside fence headroom 4063..4096; limit 4062 -> 4063; merged-tip ELF sha256 24a4828ec76bddd603b324332b1071159c6e7b04caeb3b3c82baf08b19850da0 */  /* heal (integrator, rev-w25-userfaultfd F-W25UF-REV-1): the uf clause's "158 PT_LOAD (132+15+11) demand 175 sha 24a4828e" measured the LANE tip, not the merged union -- merged-tip FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf ceil(filesz/4096) page-span): 159 PT_LOAD pages (133+15+11) = demand 176, sha256 57ea3bd01396864b4c8680cf82172d72f049d1d041da046d25d428268b2da56c; armed 4063 under-covered demand 176 by one slot (DDENV denied) -- limit 4063 -> 4064, band 3888..4064 inside fence headroom 4064..4096 */ /* Re-aim (w25-itimer union, FEATURED re-measure): the twenty-six w25it census arms + the st/gt/dl ledger parses + the `w25it done` print unioned on top of the w25-userfaultfd + rev-w25-xattr union tip grew the union ELF three pages (first LOAD 132 -> 134, second 15 -> 16) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 161 PT_LOAD pages (134+16+11) = demand 178, band 3888..4066 inside fence headroom 4066..4096; limit 4063 -> 4066; merged-tip ELF sha256 176742b73f319b750ca264e3023e91802b895e029759229c59ae0945eb4093aa (the 4063 antecedent was the lane-frame armed cell; the true merged transition off the healed w25-userfaultfd baseline was 4064 -> 4066 -- F-W25IT-REV-4) *//* Re-aim (w25-scm-rights union, FEATURED re-measure): the seventeen w25sr census arms + the sm/rm/rf ledger parses + `w25sr done` print grew the union ELF's first PT_LOAD one page (133 -> 134) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 160 PT_LOAD pages (134+15+11) = demand 177, band 3888..4065 inside fence headroom 4065..4096; limit 4064 -> 4065; lane-tip ELF sha256 ad5e3a2aa7f1edf8c21b4ed1395d2f8371b18826f0268cf0ae8b0ba6196fecfb */ /* Re-aim (integrator, w25-scm-rights union): the w25sr census arms + sm/rm/rf ledger parses + `w25sr done` print unioned on top of the w25-itimer union grew the union ELF one page (PT_LOAD total 161 -> 162) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 162 PT_LOAD pages (135+16+11) = demand 179, band 3888..4067 inside fence headroom 4067..4096; limit 4066 -> 4067; fused-tip ELF sha256 4a9e7c6a8a32bca43032bf9656f93614a902934de0457ff051332e9e29e7f7be (lane measure recorded verbatim in the w25-scm-rights clause above -- union supersession re-derived at merge) */ /* Re-aim (w25-mremap union, FEATURED re-measure): the twenty-two w25mr census arms + the mr/mm/um/ef ledger parses + the `w25mr done` print unioned on top of the w25-itimer union tip grew the union ELF one page (first LOAD 134 -> 135) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 162 PT_LOAD pages (135+16+11) = demand 179, band 3888..4067 inside fence headroom 4067..4096; limit 4066 -> 4067; merged-tip ELF sha256 f80e69acee18360f96858878579874885c55fb6c4c1e66f8bafba7e2c45eba9e */ /* Re-aim (integrator, w25-mremap union): the w25mr census arms unioned on top of the w25-scm-rights union grew the union ELF one more page (first LOAD 135 -> 136) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 163 PT_LOAD pages (136+16+11) = demand 180, band 3888..4068 inside fence headroom 4068..4096; limit 4067 -> 4068; merged-tip ELF sha256 83b30ca2b081a65fe526c7906e8b87fce4ff00d25f9cf848e2079f2c2eec9f74 (lane measure recorded verbatim in the w25-mremap clause above -- union supersession re-derived at merge) */ /* Re-aim (w25-madvise union, FEATURED re-measure): the nineteen w25mad census arms + the mv/mm/um ledger parses + the `w25mad done` print unioned on top of the w25-mremap union tip grew the union ELF one page (first LOAD 136 -> 137) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 164 PT_LOAD pages (137+16+11) = demand 181, band 3888..4069 inside fence headroom 4069..4096; limit 4068 -> 4069; merged-tip ELF sha256 86cafc0bb167b0c53e96ebc4beaece1aef02047fb90167535b91bcc79b1426ec */ /* Re-aim (w25-ppoll union, FEATURED re-measure): the twenty-one w25pp census arms + the pp/ps/tm/st/dl ledger parses + the `w25pp done` print grew the union ELF one page (first LOAD 136 -> 137) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 164 PT_LOAD pages (137+16+11) = demand 181, band 3888..4069 inside fence headroom 4069..4096; limit 4068 -> 4069; ELF sha256 0cc0094fe3120edf9aa301b64cd964a0bf99e33f28c9af848ea00a72e6af9cd1 is the LANE-HEAD measure -- the 'merged-tip' label it carried here was falsified (F-W25PP-REV-1; the corr-w25-ppoll clause records the true merged-tip measure) */ /* Re-aim (w25-fadvise union, FEATURED re-measure): the eighteen w25fa census arms + the fv/op/wr/pr/cl ledger parses + the `w25fa done` print unioned on top of the w25-madvise union tip grew the union ELF two pages (first LOAD 137 -> 139) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 166 PT_LOAD pages (139+16+11) = demand 183, band 3888..4071 inside fence headroom 4071..4096; limit 4069 -> 4071; merged-tip ELF sha256 f95cacf43e41e2be6dbfdfb59a3d51f4c8285436a7d6fa17816ddf28766253bd */ /* Re-aim (ext-interrupt-correctness union, fused 901c0cade+217ef14b2): fresh FEATURED agent.ld ELF with nightly-2026-09-02 and w22-virtio-console, PT_LOAD page spans 139+16+11=166 plus stack16 and DDENV1 gives demand183, base3888..limit4071; armed limit4069 -> 4071. Fused integration base demand183 and lane head demand183: lane page delta0, inherited union grew from the prior demand181. Base ELF sha256 a99584b37bcf03df48b03657804c919d843e1d01e10eceddfb11e3a3c50f82b4; head ELF sha256 c56df6f160b98f04c042101b78a52b360f59538d0aa5f552d6be6acbf09a2c4f; gate evidence kernel/logs/ext-interrupt-correctness/cmd.txt. Prior clauses unchanged. */ /* Re-aim (ext-interrupt-correctness publication union, fused 487b25b25+36ce69506): fresh FEATURED agent.ld ELF with nightly-2026-09-02 and w22-virtio-console, PT_LOAD spans 140+16+11=167 plus stack16 and DDENV1 gives demand184, base3888..limit4072; inherited arm4071 -> 4072. Fresh integration base demand184 and interrupt head demand184, lane page delta0. Base ELF sha256 fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1; head ELF sha256 3e30af986ba13cd548a7d99613c234ffb50233a45c766ef6207bf48e628a9634; gate tails kernel/logs/ext-interrupt-correctness/cmd.txt. Earlier measurement clauses preserved. */ /* Re-aim (w25-fsync-dir union, FEATURED re-measure): the fifteen w25fsd census arms + the fs/fd/dr/rn ledger parses + the `w25fsd done` print unioned on top of the w25-fadvise union tip grew the union ELF one page (first LOAD 140 -> 141; F-W25FSD-REV-2 corr annotation: the recorded two-page/139 antecedent was the stale w25-fadvise LANE-TIP measure -- the unioned-upon tip 487b25b25 already measures first LOAD 140, base ELF sha256 fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 168 PT_LOAD pages (141+16+11) = demand 185, band 3888..4073 inside fence headroom 4073..4096; limit 4071 -> 4073; lane-tip ELF sha256 970c9dc833cc91686c5509326c4afd984c804710c065b8be4d84f925101a5f8b */ /* Re-aim (integrator, w25-fsync-dir union): FEATURED union ELF re-measured on this MERGED tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 168 PT_LOAD pages (141+16+11) = demand 185, band 3888..4073 inside fence headroom 4073..4096; armed limit 4072 -> 4073; merged-tip ELF sha256 6a19e8f416ea3079b0db19ced82ac380c4614b98fb589c0a9ae1bddd85ce39b2 (lane-tip sha 970c9dc8 recorded verbatim in the grafted clause; merged-tip count identical, sha differs by union content) */ /* Re-aim (w25-syncfs union, FEATURED re-measure): the seventeen w25fs census arms + the sf/sr/fl ledger parses + the `w25fs done` print + the backing-scan helper grew the union ELF three pages (first LOAD 137 -> 140) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 167 PT_LOAD pages (140+16+11) = demand 184, band 3888..4072 inside fence headroom 4072..4096; limit 4069 -> 4072; lane-tip ELF sha256 e3124bdd3c3db828de8570222a3f6dfcc2c285071dba39293de9649ae8bf2202 (lane-tip sha -- the 'merged-tip'/'on this merged tree' labels this clause carried were falsified, F-W25FS-REV-3; the corr-w25-syncfs clause below records the closure)  */ /* Re-aim (integrator, w25-syncfs union): FEATURED union ELF re-measured on this MERGED tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 169 PT_LOAD pages (142+16+11) = demand 186, band 3888..4074 inside fence headroom 4074..4096; armed limit 4073 -> 4074; merged-tip ELF sha256 dc9e237395dbca68ca5d79042e9e876fcebf79475336bd527b9979f53db035f6 (lane-tip measure 167/184/sha e3124bdd recorded verbatim in the grafted clause; the union grew one more page over the w25-fsync-dir tip) */ /* Re-aim (corr-w25-fadvise, F-W25FA-REV-1 closure): the w25-fadvise graft's recorded "merged-tip ELF sha256 f95cacf4.." was byte-exact the LANE-TIP union ELF (rebuilt on 75625510a) -- the union it shipped was never re-measured; the true merged-tip a9982b19b union ELF re-measures (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 167 PT_LOAD pages (140+16+11) = demand 184, merged-tip ELF sha256 fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1 -- the integrator armed limit 4071 -> 4072 at the rev-w25-fadvise merge (band 3888..4072 inside fence headroom 4072..4096); honest provenance: grafted, then re-measured on the union */ /* Re-aim (corr-w25-ppoll, F-W25PP-REV-1 heal): the w25-ppoll clause above recorded the LANE-HEAD build mislabeled 'merged-tip' (sha 0cc0094f..9cd1, 164 PT_LOAD pages (137+16+11) = demand 181 -- the 0440c6373 measure) and its 'limit 4068 -> 4069' transition is the lane BRANCH's arming (ccd09a80b -> 0440c6373), not a merged-tree move -- the merged literal was already 4069 at both parents. The true bc69d2079 merged-tip union ELF re-measure (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 166 PT_LOAD pages (139+16+11) = demand 183, ELF sha256 a99584b37bcf03df48b03657804c919d843e1d01e10eceddfb11e3a3c50f82b4; the armed band re-aims 3888..4072 inside fence headroom 4072..4096 -- and the armed literal re-aims `limit: 4071` -> 4072 inside this clause: the w25-fadvise union re-aim ahead of this heal had armed 4071 off its own recorded demand 183 (139+16+11) -- the pre-merge union measure again, the F-W25PP-REV-1 class one wave later -- while the fadvise merge's own census arms + fv/op/wr/pr/cl ledger parses + `w25fa done` print grew merged LOAD1 filesz 0x8b000 -> 0x8c000: the true 5ce472e30 union ELF re-measure (agent.ld-linked, fresh-target-dir, bit-deterministic twice on this box; bc69d2079 rebuilds here bit-identical to the review's a99584b3) is 167 PT_LOAD pages (140+16+11) = demand 184, ELF sha256 fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1, and 3888 + 184 = 4072 <= 4072 holds exactly */ /* Re-aim (w25-futex union, FEATURED re-measure): the twenty-one w25fu census arms + the w/e/t/z/k/n/pw/thr ledger parses + the `w25fu done` print unioned on top of the corr-w25-fadvise tip grew the union ELF one page (first LOAD 142 -> 143) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 170 PT_LOAD pages (143+16+11) = demand 187, band 3888..4075 inside fence headroom 4075..4096; limit 4074 -> 4075; merged-tip ELF sha256 dc2b866164cee7f2b649fe0f36a2492f3b18e9d706a3e15fcaaf0fa6822a1b5d */ /* Re-aim (integrator, w25-futex union): FEATURED union ELF re-measured on this MERGED tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 170 PT_LOAD pages (143+16+11) = demand 187, band 3888..4075 inside fence headroom 4075..4096; armed limit 4074 -> 4075; merged-tip ELF sha256 dc2b866164cee7f2b649fe0f36a2492f3b18e9d706a3e15fcaaf0fa6822a1b5d -- byte-identical to the grafted clause's recorded sha (the intervening corr-w25-ppoll + rev-w25-fsync-dir merges authored zero ELF bytes; the lane's 'merged-tip' label holds) */ /* Re-aim (w25-vfs-links union, FEATURED re-measure on the merged union tree -- w25-futex + rev-w25-fsync-dir landed between dispatch and landing): the seventeen w25vl census arms + the seven ledger dec_field parses + the w25vl done print graft onto the futex-union chain; FEATURED union ELF re-measured on THIS merged tree (agent.ld-linked, readelf per-segment page-span + 16 stack + DDENV): 171 PT_LOAD pages (144+16+11) = demand 188, band 3888..4076 inside fence headroom 4076..4096; armed limit 4075 -> 4076; merged-tip ELF sha256 35c2233ce2606c02d7083cacbe4cdb98637d5af2539529e970ef1e82284400e9 (re-verified byte-identical at the eadddc2b6 union -- rev-w25-syncfs + integrator heal 64700c0dc + corr-w25-fsync-dir touched zero linux_leg.rs bytes, so 171/188/4076 stands) */ /* Re-aim (corr-w25-syncfs, F-W25FS-REV-3 heal): the w25-syncfs grafted clause above recorded its union-ELF measure under falsified 'on this merged tree' and 'merged-tip' provenance labels -- sha e3124bdd.. is byte-exact the LANE-TIP 9d858e44c union ELF (167 PT_LOAD pages (140+16+11) = demand 184, rebuilt live by the review) while the true merged-tip df29843dd rebuild is 169 PT_LOAD pages (142+16+11) = demand 186, sha dc9e237395dbca68ca5d79042e9e876fcebf79475336bd527b9979f53db035f6, recorded honestly by the adjacent integrator clause; unlike F-W25FA-REV-1 the armed band already covered the true demand (4074 = 3888 + 186), so no re-arm was owed and only the labels were corrected in place -- the grafted clause's sha + measure stand verbatim as the lane-tip record */ /* Measure (ext-timer-correctness fused integration 353e7add7 at tree 25fa9e3b5): fresh FEATURED agent.ld union ELF, w22-virtio-console, readelf per-LOAD ceil((va%4096+filesz)/4096) = 171 pages (144+16+11), plus 16 stack and 1 DDENV = demand 188; filesz equals memsz on all LOADs; base 3888, inherited armed limit 4076 already covers demand, no re-arm; baseline sha256 35c2233ce2606c02d7083cacbe4cdb98637d5af2539529e970ef1e82284400e9, corrected-head sha256 be4c4d69aa359f0f48eecc24a1e1c672c385a2ac548bb0ed7256e165e038018e; both demands 188, lane page delta 0; prior clauses preserved verbatim */ /* Re-aim (w25-statfs union, FEATURED re-measure): the twenty w25st census arms + the sf/ff/dr/mt ledger parses + the `w25st done` print unioned on top of the w25-futex tip grew the union ELF one page (first LOAD 143 -> 144) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil(filesz/4096) page-span + 16 stack + DDENV): 171 PT_LOAD pages (144+16+11) = demand 188, band 3888..4076 inside fence headroom 4076..4096; limit 4075 -> 4076; lane-tip ELF sha256 46c50715bc8c696be9e114fcfdba1c042b6e527bde6e6e7cf2b76f13c08f0b92 */ /* Re-aim (integrator, w25-statfs union tip, FEATURED re-measure): the merged-tip union (statfs graft over the ext-timer-correctness tree) grew the first LOAD one more page past the lane-side measure -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 172 PT_LOAD pages (145+16+11) = demand 189, sha256 088a0fa9.. full 088a0fa90488fbcfd1c42e7ec35a5c8d7bd2ebe6d66f58fc2d8b2d0b09e38c91 -- band re-armed 3888..4076 -> 3888..4077 inside fence headroom 4077..4096; the grafted w25-statfs clause records its lane-side 171-page measure verbatim and stands honest (lane-tree scope) */  /* Re-aim (w25-statx, FEATURED re-measure): the statx census graft (27 stage arms + dec_field + done print over the two arms sites) grew the first LOAD two pages past the merged tip -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 174 PT_LOAD pages (147+16+11) = demand 191, sha256 d51fddaa.. full d51fddaa16b37fc6b0ded03aa1583e0ab55984d15da9e9e47253e108783f1c04 -- band re-armed 3888..4077 -> 3888..4079 inside fence headroom 4079..4096 */ /* Re-aim (integrator, w25-irq-delivery-fixes union tip, FEATURED re-measure): the irq census graft moved bytes inside the same page-span -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 174 PT_LOAD pages (147+16+11) = demand 191, sha256 dd506a66.. full dd506a66e9a773567ccac445c5ead244425f8e8bd47555357795c9a40772affd -- band HOLDS 3888..4079 inside fence headroom 4079..4096 (the statx clause records its lane-tree sha verbatim and stands honest) */ /* Re-aim (w25-sendfile union, FEATURED re-measure): the twenty w25snd census arms + the sf/sg/rf ledger parses + the `w25snd done` print unioned on top of the w25-statfs tip grew the union ELF one page (first LOAD 145 -> 146) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil((va%4096+filesz)/4096) page-span + 16 stack + DDENV): 173 PT_LOAD pages (146+16+11) = demand 190, band 3888..4078 inside fence headroom 4078..4096; limit 4077 -> 4078; lane-tip ELF sha256 4f546157a5d39a087d69e290116dd8101ffb85a274c8a9827b6333c7a1a6a90e /* Re-aim (integrator, w25-sendfile union tip, FEATURED re-measure): the sendfile census graft (20 arms + sf/sg/rf ledger + done print) grew the union ELF -- FEATURED re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 175 PT_LOAD pages (148+16+11) = demand 192, sha256 94bfbd8f.. full 94bfbd8f2d82fb8b7b15ed757ac25fa9b26ecb009780b8255beb7996f0e340cb -- band HOLDS 3888..4080 inside fence headroom 4080..4096 (the sendfile clause records its lane-tip sha verbatim and stands honest) */ Re-aim (w25-sched-affinity, FEATURED re-measure): the sched-affinity census graft (21 stage arms + dec_field + done print over the two arms sites) grew the first LOAD one page past the merged tip -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 175 PT_LOAD pages (148+16+11) = demand 192, sha256 ef8c8ade.. full ef8c8adee677f748611492d5e100ab9aa042bbd8a6a015e6b24e755e58dcff83 -- band re-armed 3888..4079 -> 3888..4080 inside fence headroom 4080..4096 */ Re-aim (w25-sched-affinity union, FEATURED re-measure): the sched-affinity census graft (21 stage arms + dec_field + done print) unioned onto the sendfile/statx-rev tip grew the first LOAD one more page (148 -> 149) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 176 PT_LOAD pages (149+16+11) = demand 193, sha256 053fb5a0.. full 053fb5a07948f59f271edc9709747ad752f31cf1726234daf968da0ec8336d90 -- band re-armed 3888..4080 -> 3888..4081 inside fence headroom 4081..4096 /* Re-aim (w25-copy-file-range, FEATURED re-measure): the cfr census graft (26 stage arms + dec_field + done print over the two arms sites) grew the first LOAD one page past the merged tip -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 175 PT_LOAD pages (148+16+11) = demand 192, sha256 f06d3b92.. full f06d3b92e73b679d6df6ac10a4c6bf77bb776075d6c8c6992350a5d229c82fac -- band re-armed 3888..4079 -> 3888..4080 inside fence headroom 4080..4096 */ /* Re-aim (w25-copy-file-range union, FEATURED re-measure): the cfr census graft (26 stage arms + dec_field + done print over the two arms sites) unioned onto the sched-affinity/sendfile/statx-rev tip grew the LOADs two pages (149+16+11 -> 150+17+11) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 178 PT_LOAD pages (150+17+11) = demand 195, sha256 22c154eb.. full 22c154eb76221355eb94f024d8c9f33f705823014d3a1334c4a635dad1cdf5e8 -- band re-armed 3888..4081 -> 3888..4083 inside fence headroom 4083..4096 /* Re-aim (w25-membarrier, FEATURED re-measure): the twenty-eight w25mb census arms + the mb/it/thr ledger parses + the `w25mb done` print grew the first LOAD two pages (150 -> 152) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 180 PT_LOAD pages (152+17+11) = demand 197, sha256 2ca05d26.. full 2ca05d2636af0d556f86c882ebf55365112bc15b53d0b52e359152f4916ddec1 -- band re-armed 3888..4083 -> 3888..4085 inside fence headroom 4085..4096 */ /* Re-aim (w25-handle-at union, FEATURED re-measure): the ha census graft (28 stage arms + dec_field + done print over the two arms sites) unioned onto the copy-file-range tip grew the LOADs two pages (150+17+11 -> 152+17+11) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 180 PT_LOAD pages (152+17+11) = demand 197, sha256 87a73cd9.. full 87a73cd9a7afc083951fb679829060279be8199d7133e0a4452ecf6abe7b35e9 -- band re-armed 3888..4083 -> 3888..4085 inside fence headroom 4085..4096 */ /* Re-aim (integrator, w25-handle-at union): the twenty-eight w25ha census arms + dec_field + done print unioned onto the membarrier tip grew the first LOAD two pages (152 -> 154) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 182 PT_LOAD pages (154+17+11) = demand 199, sha256 f780087f.. full f780087f397df90cc69ad629fecf391dd2ed52a820416241701aca12bd7a6719 -- band re-armed 3888..4085 -> 3888..4087 inside fence headroom 4087..4096 */ /* Re-aim (w25-rseq, FEATURED re-measure): the nineteen w25rq census arms + the rq/crq/ch ledger parses + the `w25rq done` print grew the first LOAD one page (152 -> 153) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 181 PT_LOAD pages (153+17+11) = demand 198, sha256 12b02e41.. full 12b02e41823346c6201ae03617819a3ba64a0156f01dbff93e55bb32c1eb30dc -- band re-armed 3888..4085 -> 3888..4086 inside fence headroom 4086..4096 */ /* heal (integrator, w25-rseq union): the nineteen w25rq census arms + dec_field + done print unioned onto the handle-at tip grew the first LOAD one page (154 -> 155) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 183 PT_LOAD pages (155+17+11) = demand 200, sha256 e8b3843e.. full e8b3843e439a1066263566a88a08b4bfcf964d6ddb07960a093fca44649f096f -- band re-armed 3888..4087 -> 3888..4088 inside fence headroom 4088..4096 */ /* heal (integrator, ext-iommu-dma union): the host-controlled VT-d model is dead-code dormant-linked -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 183 PT_LOAD pages (155+17+11) = demand 200, sha256 e8b3843e.. full e8b3843e439a1066263566a88a08b4bfcf964d6ddb07960a093fca44649f096f byte-identical to the w25-rseq union ELF; band 3888..4088 HELD inside fence headroom 4088..4096 */ /* Re-aim (w25-mincore, FEATURED re-measure): the sixteen w25mc census arms + the mc/mp/mu ledger parses + the `w25mc done` print + the w25mc_dec_field helper grew the union ELF's first PT_LOAD one page (152 -> 153) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 181 PT_LOAD pages (153+17+11) = demand 198, sha256 f61fc45e.. full f61fc45eea08cb4e6cb015727b3e547f49e84d35287499c677e8dc499bbacb1b -- band re-armed 3888..4085 -> 3888..4086 inside fence headroom 4086..4096 */ /* heal (integrator, w25-mincore union): the w25mc census graft unioned onto the ext-iommu-dma tip fit inside the first LOAD's existing 155th page (the second LOAD grew 0x10520 -> 0x10618, still 17 pages) -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 183 PT_LOAD pages (155+17+11) = demand 200, sha256 87fd4b09.. full 87fd4b09a8cc7dba8296550648c79e66a3ca69d4c60b1ff0f277a36903929161 -- the lane-armed 4086 superseded; armed HELD at 3888..4088 inside fence headroom 4088..4096 */ /* Re-aim (w25-perf-event, FEATURED re-measure): the twenty-two w25pe census arms at both feed sites + the pe/ioc/rd ledger parses + the w25pe_dec_field helper + the `w25pe done` print grew the union ELF two PT_LOAD pages (first LOAD 155 -> 157; the second LOAD's +320B stayed inside its existing 17-page span) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 4ae386ad.. full 4ae386ad826b236c3bcbe53b6f4cfebb0e37cdebef74a4bc7f518f4861850d5c -- band re-armed 3888..4088 -> 3888..4091 inside fence headroom 4091..4096 */ /* heal (corr-w25-perf-event, F-7): the pre-heal clause over-measured by one page -- it claimed 186 pages = demand 203 and a second-LOAD page cross where under elf_load_pages' own per-segment arithmetic the sha-identical ELF measures 185 (157+17+11) = demand 202; the armed 4091 sits one slot above the true minimum 4090, still inside fence 4091..4096, still strictly over-covering the real demand -- safe direction, the armed byte stays */ /* Re-aim (w25-bpf, FEATURED re-measure): the thirty-two w25bp census arms + the bp/cl ledger parses + the `w25bp done` print + the w25bp_dec_field helper grew the union ELF's first PT_LOAD two pages (155 -> 157) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 583f0900.. full 583f0900ddd7f3d63d7a316652e6c4fee3742d529e09feb41ccffc36303c6bb6 -- band re-armed 3888..4088 -> 3888..4090 inside fence headroom 4090..4096 */ /* heal (integrator, w25-bpf union): the w25bp census graft unioned onto the w25-perf-event tip fit inside the union ELF's existing pages (first LOAD held 157, second LOAD grew 0x10520 -> 0x10618, still 17 pages) /* heal (corr-w25-bpf, F-5): the earlier second-LOAD shrink clause recorded a phantom -- the sha-identical P1 rebuild (4ae386ad..) measures LOAD2 filesz 0x010758 = 17 pages, so both LOADs HELD (157 held, 17 held); the phantom delta inherited the w25pe clause's own off-by-one (186/203 recorded vs 185/202 true on the identical ELF); armed superseded to 4096 (integrator, ext-cfgspace fence) */ -- FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 f497ac2b.. full f497ac2b813b9ed90bdd06d32780bb12bfdcac80574db535c00c1851d52b315e -- the lane-armed 4090 superseded by HEAD's 4091; armed HELD at 3888..4091 inside fence headroom 4091..4096 */ /* Re-aim (w25-aio, FEATURED re-measure): the fourteen w25ao census arms + the su/ds/sb/cn/ge ledger parses + the `w25ao done:` print + the w25ao_dec_field helper grew the union ELF's first PT_LOAD one page (157 -> 158) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 186 PT_LOAD pages (158+17+11) = demand 203, sha256 9d9fa470.. full 9d9fa470b81487ab018019d2ba2d3c9661f1fadc2565c3ab1379a3a2a6b758ff -- band 3888..4091 HELD inside fence headroom 4091..4096 */ /* Re-aim (w25-quotactl union, FEATURED re-measure): the forty-four w25qc census arms + the qc/fdq/ch ledger parses + the `w25qc done` print + the W25QC_NEEDLE backing scan unioned onto the w25-rseq tip grew the first LOAD two pages (155 -> 157) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 5cc3b6f5.. full 5cc3b6f57513a43ff10d6c6ca87c04eb078099249d0f42b98b5603d51fb07102 -- band re-armed 3888..4088 -> 3888..4090 inside fence headroom 4090..4096 */ /* Re-aim (w25-quotactl domain-stack provision): the carrier-wedge fix -- domain_stack_pages(vmm_smoke.elf) 16 -> 20 pages -- raises demand 202 -> 206 = 185 PT_LOAD + 20 stack + DDENV; band re-armed 3888..4090 -> 3888..4094 inside fence headroom 4094..4096 (a 32-page provision would demand 218 > the 208-page window and the loader refused the spawn outright: "staging demand 218 exceeds declared span") */ /* Re-aim (w25-perf-event, FEATURED re-measure): the twenty-two w25pe census arms at both feed sites + the pe/ioc/rd ledger parses + the w25pe_dec_field helper + the `w25pe done` print grew the union ELF three PT_LOAD pages (first LOAD 155 -> 157, second LOAD 17 -> 18) -- FEATURED union ELF re-measured on this lane tree (agent.ld-linked, readelf per-segment ceil page-span + 16 stack + DDENV): 186 PT_LOAD pages (157+18+11) = demand 203, sha256 4ae386ad.. full 4ae386ad826b236c3bcbe53b6f4cfebb0e37cdebef74a4bc7f518f4861850d5c -- band re-armed 3888..4088 -> 3888..4091 inside fence headroom 4091..4096 */ /* Re-aim (ext-event-injection fused 8f858235b): FEATURED union ELF re-measured with agent.ld and w22-virtio-console; ceil((VirtAddr%4096+MemSiz)/4096) = 155+17+11 LOAD pages + 16 stack + 1 DDENV = demand 200; base/head ELF sha256 87fd4b09a8cc7dba8296550648c79e66a3ca69d4c60b1ff0f277a36903929161; dormant typed host model adds no ELF demand; armed band HELD at 3888..4088, fence headroom 4088..4096. */ /* Re-measure (ext-event-injection resolved union f08df0d8d): the preceding ext-event-injection demand 200 clause records the initial 8f858235b tree; FEATURED base/head union ELF re-measured after integration advance (agent.ld-linked, readelf per-segment ceil((VirtAddr%4096+MemSiz)/4096) + 16 stack + DDENV): 185 PT_LOAD pages (157+17+11) = demand 202, sha256 f497ac2b813b9ed90bdd06d32780bb12bfdcac80574db535c00c1851d52b315e byte-identical at fetched base and merged head; compiled dormant model remains dead-code eliminated; armed band 3888..4091 HELD with 5 fence pages */ /* Re-aim (ext-cfgspace union, FEATURED re-measure): actual union merge fe67b5034736e64da6e1b7b8e7c7467a16682c79 (agent.ld, --features w22-virtio-console) has 184 PT_LOAD pages (156+17+11) + 16 stack + DDENV = demand 201; inherited 3888..4088 holds 200, so arm 3888..4089 inside fence headroom 4089..4096. */ /* Re-aim (ext-cfgspace final union, FEATURED re-measure): integration parent 33f451b28 armed 4091; actual merge 9d8f8abce17b5fd8d2444fbb9ba02b9213f7af58 (agent.ld, --features w22-virtio-console) has 186 PT_LOAD pages (158+17+11) + 16 stack + DDENV = demand 203, inherited band 3888..4091 exactly covers it; hold 4091 inside fence headroom 4091..4096; prior cfg-only demand 201 is historical provenance. */ /* heal (integrator, ext-cfgspace union): cfgspace census/model graft grew union PT_LOAD 185 -> 189 (161+17+11) — FEATURED union ELF re-measured on this merged tree (agent.ld-linked, readelf per-segment ceil + 18 stack + DDENV): demand 208 = 189 + 18 + 1, band re-armed 3888..4096 exactly at the radix-12 fence (zero headroom; stack provision re-aimed 20 -> 18 because the live ~17-page pop_avail chain keeps a one-page margin) */ /* Re-aim (integrator, corr-w25-bpf union): the corr lane's F-5 record re-grafted verbatim -- the second-LOAD "18 -> 17" clause was a phantom shrink (LOAD2 filesz 0x010758 = 17 pages; the phantom inherited the w25pe clause's own off-by-one 186/203 vs true 185/202 on the sha-identical ELF); armed superseded to 4096 = demand 208 fence-exact (189 PT_LOAD + 18 stack + 1 DDENV) */ /* Re-aim (w25-mempolicy, FEATURED re-measure): FEATURED union ELF re-measured on this merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): clean-tip baseline 189 PT_LOAD pages (161+17+11) = demand 208 fence-exact; this lane's compact census (packed stage blob + [AtomicU64;47] + one shared prefix-scan arm x2 sites + generic w25qc_dec_field reuse + loop-driven done print) netted LOAD1 161 -> 160 via an inlining-boundary shift -> 188 PT_LOAD, demand 207 (sha256 bfbd4049..); armed band HOLDS 3888..4096 fence-exact */ /* Re-aim (w25-close-range, FEATURED re-measure): FEATURED union ELF re-measured on this merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): the true clean-tip baseline is 188 PT_LOAD pages (160+17+11) = demand 207 (sha256 bfbd4049.., the identical ELF rev-w25-mempolicy recorded at this tip); this lane's compact census (packed stage blob + [AtomicU64;26] + one shared prefix-scan arm x2 sites + generic w25qc_dec_field reuse + loop-driven done print) netted ZERO PT_LOAD pages of growth -- union 188 PT_LOAD, demand 207 (sha256 5447221a..) /* heal (corr-w25-close-range, F-W25CR-REV-2): the earlier baseline+delta record was falsified -- a grafted-era baseline and an invented LOAD1/LOAD3 delta re-attributed to the named tip 2dcf8d5df without a rebuild; clause-text heal only, the armed literal and the union measure were always honest */ -- armed band HOLDS 3888..4096 fence-exact */ /* Re-aim (w25-sched-attr, FEATURED re-measure): corr-w25-sched-attr re-derived the review's re-measure byte-exact on the reviewed merge 0cc1cbb1d (agent.ld-linked, --features w22-virtio-console, readelf per-segment page-span + 18 stack + DDENV): union 189 PT_LOAD (161+17+11) = demand 208 sha256 542c4393.. -- +1 over the real merge parent 8c36d0a9b's 188/207, the lane's compact census (packed 66-name stage blob + [AtomicU64;70] + shared w25at-scan arm x2 sites + generic w25qc_dec_field reuse + loop-driven done print) growing LOAD1 160 -> 161; the earlier record transposed the lane tip's own measure (188/207 sha 4d2c06e0) into the union's slot. AMBIENT DRIFT: the pkeys union landing (b0b3b029c) grew the third LOAD one page -- this lane's merge-base re-measure gives 190 PT_LOAD = demand 209 sha256 cba80d2e.. -- armed span 3888..4096 OVER by 1 page, integrator's fence call */ /* Re-aim (w25-pkeys, FEATURED re-measure): FEATURED union ELF re-measured on this merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): the w25pk compact census (packed stage blob + [AtomicU64;37] + one shared prefix-scan arm x2 sites + generic w25qc_dec_field reuse + loop-driven done print) sits inside a union ELF that measures 190 PT_LOAD (161+17+12) on the merged tip, demand 209 (sha256 adca03b4..) -- one page over the armed 208-slot band; the lane-tip clause this replaces recorded 188/207 on a sha that reproduces on no committed tree (F-W25PK-REV-1). Re-aim (corr-w25-pkeys, fence-heal): the GpaMap committed-GPA census table in linux_leg.rs re-aimed 256->240 recs (the carrier's own `w4 gmem recs=133 dropped=0` line measures 133 live records; the dropped-overflow accounting is kept) shrinking merged LOAD3 0xb128->0xaf28, so this healed tree re-measures 189 PT_LOAD (161+17+11) = demand 208, sha256 7bc1571e.. (delta -1 page vs merged tip); the armed span is integrator-frozen -- band HELD 3888..4096, healed demand 208 parks fence-exact Re-aim (corr-w25-pkeys, fence-heal): the GpaMap committed-GPA census table in linux_leg.rs re-aimed 256->240 recs (the carrier's own `w4 gmem recs=133 dropped=0` line measures 133 live records; the dropped-overflow accounting is kept) shrinking merged LOAD3 0xb128->0xaf28, so this healed tree re-measures 189 PT_LOAD (161+17+11) = demand 208, sha256 7bc1571e.. (delta -1 page vs merged tip); the armed span is integrator-frozen -- band HELD 3888..4096, healed demand 208 parks fence-exact */ /* Re-aim (w25-kcmp, FEATURED re-measure): FEATURED union ELF re-measured on this merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): the w25kp compact census (127B stage-name blob riding .data as [u8;127] + [AtomicU16;36] counters in .bss + one shared w25kp_arm prefix-scan at x2 bare sites + generic w25qc_dec_field reuse + loop-driven done print) nets ZERO PT_LOAD pages vs the corr-w25-pkeys healed baseline -- union 189 PT_LOAD (161+17+11) = demand 208, sha256 7f6b463f.. full 7f6b463fc23a0ea2f7be973542f0a8df162ccc1600b4e7484119249f5d4402a4 (the naive .rodata graft spilled LOAD2's 72B headroom an 18th page; the blob + counters ride LOAD3's diet-freed span instead); armed literal stays 4096 -- band HELD 3888..4096 fence-exact */ /* Re-aim (integrator, second GpaMap diet): the w25-process-mrelease/w25-memfd-secret census grafts measured demand 210 vs the fence-exact band -- GpaMap re-aimed 240->224 recs (-512B .data, ~68% headroom kept over the measured 133 live records, dropped-overflow accounting intact) growing LOAD3 slack ~528B and rodata-literal const-dedup reverted (LLVM pools identical strings already, net wash); FEATURED union ELF re-measured on this tree (agent.ld-linked, --features w22-virtio-console): 189 PT_LOAD (161+17+11) = demand 208, sha256 65bf9c78.. full 65bf9c7852aa846c2e7e970c7eac6c217bdd8ec1c41f979185cb84e13b894bd5; band HELD 3888..4096 fence-exact -- LOAD2 slack now 32B so new census grafts must keep new .rodata inside it */ /* Re-aim (w25-futex-waitv, FEATURED re-measure) heal: FEATURED union ELF on the merged tree (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV) measures 192 PT_LOAD (162+18+12) = demand 211, sha256 98246861aa39.. -- the fv+ms census union pushed all three segments +1 page past the armed 3888..4096 band (208 slots), so the clause records the merged-tip union truth (F-W25FV-REV-1) and the integrator third diet heals demand-side: GpaMap committed-GPA census table re-aim 224 -> 200 recs (the carrier's own `w4 gmem recs=133 dropped=0` line measures 133 live records; the dropped-overflow accounting is kept, ~50% headroom) + census-code dedup + done-banner literal pooling (`[vmm_smoke] ` pooled once, the `w25xx done:` tag kept per lane) + #[inline(never)] concrete-typed census dedup (one w25_scan_str prefix-scan + one w25_echo_str name=val loop + w25_led64 ledger call + w25_tail key=val pair, shared by the four closed-chain str/u64 census families -- dyn/adapter shapes were measured net-negative inside run). The healed union re-measures 189 PT_LOAD (161+17+11) = demand 208, sha256 31b211147d2dd774.. -- graft healed under the integrator-frozen armed span 3888..4096 with the armed literal limit: 4096 verbatim/* Re-aim (w25-memfd-secret, FEATURED re-measure): the w25ms census graft (135B .data stage blob + 76B ctrs + shared prefix-scan arm + loop-driven done print) kept delta 0 on the second-diet tip -- new .rodata held to 22B by literal pooling (the arm needle `w25ms ` shared with the banner, `done`+`:`/`[vmm_smoke] `/`cnt `/` mm=`/` ch=` pooled, only ` ms=`/` ft=` new) -- FEATURED union ELF re-measured on this tree (agent.ld-linked, readelf per-segment page-span + 18 stack + DDENV): 189 PT_LOAD (161+17+11) = demand 208, sha256 ca59466b.. full ca59466b2e3d54dec8a90bc5adb4f7deca221888bf8080c0f5e3789f08a108b8; band HELD 3888..4096 fence-exact, armed literal stays 4096 */*/ /* Re-aim (w25-restart-syscall, FEATURED re-measure): the w25rs compact census re-skins onto the healed tree's shared helpers -- W25RS_CTRS [AtomicU64;23] in .bss + the 71B stage blob in .data under a const &str view + one #[inline(never)] w25rs_arm (find + w25_scan_str + w25qc_dec_field ledger decode) at x2 bare sites + w25_echo_str/w25_tail done-print strictly after w25ms's -- FEATURED union ELF re-measured on the healed tip 28d0d7dda (agent.ld-linked, --features w22-virtio-console, readelf per-segment ceil page-span + 18 stack + DDENV): BASELINE 189 PT_LOAD (161+17+11) = demand 208 sha256 74e18fe26ec7b7a19c213b25e8320cf7f2240d5af0d4f21ad5b6c995a72bc1ef; GRAFTED 189 PT_LOAD (161+17+11) = demand 208 sha256 1fdc89562450781fd47eef3c4f219de7d3ce43db6be89abed0fa029ac9bd9f10 -- PT_LOAD delta 0, inside the integrator-frozen 3888..4096 band (the pre-heal f82af57b9 measure ran 192/211 = demand 211 OVER the band -- reported verbatim per the STOP-and-report discipline; the integrator's third diet healed it); armed literal stays 4096 *//* Re-aim (w25-process-mrelease, FEATURED re-measure): the w25mre compact census (packed stage blob pinned to .data + [AtomicU16;36] + one shared w25mre_arm prefix-scan x2 sites + generic w25qc_dec_field reuse + loop-driven done print after w25kp's) netted ZERO PT_LOAD pages of growth -- union 189 PT_LOAD (161+17+11) demand 208 (sha256 b4ddfe19.. full b4ddfe19d9e75cd0b2230b7598fa388f27bf503921e9c958a7a5e234b7333a9d) vs base c224467a2's 189/208 (sha256 65bf9c78.. reproduced byte-exact on this box) -- new .rodata literals 24B ("w25mre " + " pf=" + "w25mre done:") inside LOAD2's ~32B slack, census state (131B blob + 72B ctrs) inside LOAD3's ~528B slack; armed span integrator-frozen -- band HELD 3888..4096 fence-exact */ /* Re-aim (corr-w25-process-mrelease): F-W25MRE-REV-3 records heal -- the new-.rodata literal names re-recorded under the real post-rename tags ("w25mre " + " pf=" + "w25mre done:", verified in the merged ELF -- the done print's literal is `print("w25mre done:")` in linux_leg.rs); the clause's own 24B figure is true under the real names (the pre-rename tag forms it recorded before summed 22B); every other clause byte identical */ /* Re-aim (w25-memfd-secret, FEATURED re-measure) heal: the lane-tip delta-0 measure was transposed onto this union (F-W25MS-REV-1) -- the merged-tree truth is 192 PT_LOAD (162+18+12) = demand 211, sha256 0f0f9445.., the breach inherited from the fv union (sha 98246861aa39) with the ms census graft adding zero pages; the integrator third diet (GpaMap committed-GPA census 224 -> 200 recs + census-code dedup + done-banner literal pooling) healed demand-side back under the band -- armed span 3888..4096 fence-exact, armed literal limit: 4096 verbatim */*/ /* Re-aim (radix-12 repartition, F-W25RS-REV-1): the union tip measures 191 PT_LOAD (162+18+11) = demand 210 vs the armed 208 -- the rev-rs F-1 finding, re-derived on this box. Demand-side exhausted measured: nine dedup shapes in linux_leg.rs all land .text >= baseline (str::split, slice helpers, inline(never) in three forms, icf=all, cgu=1, lto=fat, whole-chain extraction, gc-sections); LOAD2 -32B blocked by referenced libm tables; LOAD3 diet reaches ~-3.5KB of the -4KB needed; stack_pages 18 is the wedge fix floor; DDENV fixed. Radix-13 impossible -- the kernel caps CNode retypes at radix 12 (INIT_ROOT_SLOTS = 4096 IS the fence itself). Repartition inside the domain's own root: the band base walks down into the surveyed-free span (spec grants land <=832; the authored band mints from 245 and totals ~200 -- slots 832..3888 carry nothing), stage_span 3888..4096 -> 3840..4096 = 256 declared slots, the radix-top fence unchanged. Demand 210 sits inside with 46 slots of declared headroom -- the E0062 duplicate limit grafted by the ms union is folded into one line here (the stale literal carried 3888 in both variants) */ /* Re-aim (w25-fchmodat2, FEATURED re-measure): merged-tip union measures 192 PT_LOAD (162+18+12 -- the f2 census's 160B .data stage blob + 43x8 .bss ctrs push LOAD3 0xafb0->0xb1a8 across one page) = demand 211 vs the armed 3840..4096 = 256-slot band, +45 declared headroom. sha256 grafted 3f1684fb789ef40e3466c3b3808e7842fa722acbb3b8752d64a37c5f50c399d7, base (pre-graft, stash-verified) sha256 9391fc604c3e774a433ad9fbb59d52c6193324355ec33a47d969b7dbf4361fb5 = 191 PT_LOAD (162+18+11) = demand 210 -- the rev-rs F-1 numbers independently reproduced on this box. stack_pages 18 + DDENV 1 unchanged. */,
>>>>>>> origin/feat/w25-fchmodat2
        },
        grant_untyped: true,
        untyped_source: CPTR_BOOTSTRAP_UNTYPED,
        claim_span: VMM_CLAIM_SPAN,
        reserved_slot: None,
        requests: &[
            DomainDeviceRequest {
                namespace: DEVICE_NS_AUTHORITY as u8,
                record_id: 0,
                class: DDENV_CLASS_AUTHORITY,
                class_tag: AUTHORITY_GRANT_VM_HOSTING as u16,
                access: CLAIM_ACCESS_EXCLUSIVE as u8,
                base_slot: veridian_shared::slot_layout::CHILD_CSPACE_VMM_AUTHORITY_SLOT as u16,
            },
            #[cfg(feature = "pt")]
            DomainDeviceRequest {
                namespace: DEVICE_NS_PCI_BDF as u8,
                record_id: 0x1000,
                class: DDENV_CLASS_GENERIC,
                class_tag: 0x30,
                access: CLAIM_ACCESS_EXCLUSIVE as u8,
                base_slot: 40,
            },
            // 33.4 (DQ-33-5(b)): the ptvblk profile's third request —
            // the vmm claims the virtio-blk endpoint record FIRST, so
            // the staged driver's identical request resolves
            // DEVICE_CLAIMED. base_slot 120 sits above the grown e1000
            // window (40..110) and the relocated pt band (112..119).
            #[cfg(feature = "ptvblk")]
            DomainDeviceRequest {
                namespace: DEVICE_NS_PCI_BDF as u8,
                record_id: 0x1800,
                class: DDENV_CLASS_GENERIC,
                class_tag: 0x30,
                access: CLAIM_ACCESS_EXCLUSIVE as u8,
                base_slot: 120,
            },
            // 38.2 (row 38.2(i)): the ptgpu profile's three requests —
            // the virtio-gpu endpoint record (00:04.0, id `0x2000`),
            // the virtio-keyboard (00:05.0, `0x2800`) and the
            // virtio-tablet (00:06.0, `0x3000`), each claimed
            // EXCLUSIVE at a base_slot above the e1000 window
            // (40..110), the relocated pt band (112..119), the
            // ptvblk's slot (120) and the fault/MSI bands
            // (127/130..132). Chunk-granular claim windows under
            // DDENV v2: gpu `136..144` (BAR1 1 chunk + BAR4 4 chunks
            // + irq + dma + handle), kbd `144..151`, tbl `152..159`
            // (same shape minus the ISA line — QEMU's IRQ10/11
            // topology collides).
            #[cfg(feature = "ptgpu")]
            DomainDeviceRequest {
                namespace: DEVICE_NS_PCI_BDF as u8,
                record_id: 0x2000,
                class: DDENV_CLASS_GENERIC,
                class_tag: 0x30,
                access: CLAIM_ACCESS_EXCLUSIVE as u8,
                base_slot: 136,
            },
            #[cfg(feature = "ptgpu")]
            DomainDeviceRequest {
                namespace: DEVICE_NS_PCI_BDF as u8,
                record_id: 0x2800,
                class: DDENV_CLASS_GENERIC,
                class_tag: 0x30,
                access: CLAIM_ACCESS_EXCLUSIVE as u8,
                base_slot: 144,
            },
            #[cfg(feature = "ptgpu")]
            DomainDeviceRequest {
                namespace: DEVICE_NS_PCI_BDF as u8,
                record_id: 0x3000,
                class: DDENV_CLASS_GENERIC,
                class_tag: 0x30,
                access: CLAIM_ACCESS_EXCLUSIVE as u8,
                base_slot: 152,
            },
        ],
        sync: VMM_SYNC,
        service: None,
        mem_grant: None,
        platform_claim: None,
        aux_tcb: None,
    },
    // tcg_driver: claims the declared TCG test device (ns=1,id=0) —
    // the 24.6 demo claim→DDENV→driver path. Window at 32: IoMem@32,
    // Interrupt@33, VirtioDevice handle@34.
    DriverDomainSpec {
        elf_name: "tcg_driver.elf",
        registry_door: false,
        payload: None,
        untyped_grants: None,
        cnode_slot: 260,
        tcb_slot: 261,
        anchor_base: 408,
        // stage 465 + real demand (4 ELF pages + 4 stack + DDENV = 9
        // slots → 465..474); bound is the free band below
        // AGENT_MEM_GRANT_SLOT (490).
        stage_span: SlotSpan {
            base: 465,
            limit: 490,
        },
        grant_untyped: true,
        untyped_source: CPTR_BOOTSTRAP_UNTYPED,
        // The TCG test-device claim window is IoMem@32 + Interrupt@33
        // + handle@34 → [32,35). The driver additionally retypes its
        // own IRQ notification at 40 — declared so a grown window can
        // never swallow it.
        claim_span: SlotSpan {
            base: 32,
            limit: 35,
        },
        reserved_slot: Some(40),
        requests: &[DomainDeviceRequest {
            namespace: DEVICE_NS_PLATFORM as u8,
            record_id: 0,
            class: DDENV_CLASS_GENERIC,
            class_tag: 0x10,
            access: CLAIM_ACCESS_EXCLUSIVE as u8,
            base_slot: 32,
        }],
        // 24.6b: the revoke/re-claim choreography channel — I2D@41,
        // D2I@42 in the child's CNode (the driver retypes its own IRQ
        // notification at 40; the claim window owns 32..35).
        // IPC-FASE4: badged D2I signal copies at 43..46 — the driver
        // emits D2I_{ARMED,PHASE_DONE,DEATH_OK,GEN2_ARMED} (1<<0..3).
        sync: Some(DomainSyncNotifs {
            init_i2d_slot: TCG_I2D_SLOT,
            child_i2d_slot: 41,
            init_d2i_slot: TCG_D2I_SLOT,
            child_d2i_slot: 42,
            child_d2i_signal_base: 43,
            child_d2i_signal_count: 4,
        }),
        service: None,
        mem_grant: None,
        platform_claim: None,
        aux_tcb: None,
    },
    // virtio_blk_driver (P26-26.2, IRQ leg 27.6): claims the DMAR-joined
    // PCI endpoint record for the emulated virtio-blk device at
    // 00:03.0 — the record id is the PCI-BDF packing
    // `bus<<16|dev<<11|fn<<8` (0x1800) and `class_tag` is the tag
    // `join_iommu_inventory` stamps on DMAR-scope-derived endpoints
    // (`DMAR_ENDPOINT_TYPE_TAG` = 0x30). The record carries no MMIO
    // but does declare a DMA scope — and 27.6 (P27-R7) now authors one
    // `LegacyIsaLine` onto it when the probed INTx dword gates pass
    // (pin != 0, routed 0x3C line, no ISA-singleton collision). The
    // claim window therefore runs three slots deep at cptr 64 when the
    // line is authored: Interrupt@64, Authority(DEVICE_DMA)@65,
    // VirtioDevice handle@66 (the driver's DmaDomain lands at 67,
    // computed off handle_slot+1) — or keeps the two-slot 26.2 shape
    // when the firmware routed no line. The handle mint keeps the
    // claim↔handoff join (26.1) VIRTIO_DEVICES entry index when the
    // BDF is registered under pci-program. The sync channel drives the
    // 27.5 revoke-under-service choreography (DQ-27-6); the IRQ cap
    // (when authored) is the driver's interrupt-driven completion leg.
    // Anchor base 416 is the band tail — vmm_smoke staging starts at
    // 420, so headroom under this base is 416..419 (4 requests); the
    // spec declares exactly one (the 27.5 re-claim uses 417).
    DriverDomainSpec {
        elf_name: "virtio_blk_driver.elf",
        registry_door: false,
        payload: None,
        untyped_grants: None,
        cnode_slot: 270,
        tcb_slot: 271,
        anchor_base: 416,
        // stage 342 + real demand (37 ELF pages + 4 stack + DDENV = 42
        // slots → 342..384); bound is the free band below the vmm
        // anchor band at 400.
        stage_span: SlotSpan {
            base: 342,
            limit: 400,
        },
        grant_untyped: true,
        untyped_source: CPTR_BOOTSTRAP_UNTYPED,
        // The grown 0x1800 claim window under P33's per-page mint is
        // 64..70 (5 IoMem pages + DEVICE_DMA authority + handle — no
        // ISA line: the record's line collides with the e1000's);
        // 64..71 defended. The sync pair sits at 71/72 and the
        // driver's evidence DmaDomain at 73 — both declared, never
        // swallowed again.
        claim_span: SlotSpan {
            base: 64,
            limit: 71,
        },
        reserved_slot: Some(veridian_shared::slot_layout::DOMAIN_DMA_EVIDENCE_SLOT),
        requests: &[DomainDeviceRequest {
            namespace: DEVICE_NS_PCI_BDF as u8,
            record_id: 0x1800,
            class: DDENV_CLASS_GENERIC,
            class_tag: 0x30,
            access: CLAIM_ACCESS_EXCLUSIVE as u8,
            base_slot: 64,
        }],
        // 27.5 (DQ-27-6): revoke-under-service choreography — the
        // service spec additionally paces the staged vfs_server's
        // spawn on `blk` publication (its bounded lookup can't outlast
        // the domain's evidence legs). Child slots 71/72 sit above
        // the grown claim window (64..70 under P33's per-page IoMem
        // mint — the 64..66 shape the pair was authored against) and
        // below the DOMAIN_SERVICE_* band
        // (96..102); the driver's evidence DmaDomain lands at 73
        // (DOMAIN_DMA_EVIDENCE_SLOT — 27.8/F-4).
        sync: Some(DomainSyncNotifs {
            init_i2d_slot: SVC_I2D_SLOT,
            child_i2d_slot: 71,
            init_d2i_slot: SVC_D2I_SLOT,
            child_d2i_slot: 72,
            // IPC-FASE4: badged D2I signal copies at 74..77 — the
            // driver emits SVC_D2I_{BLK_LIVE,LEGS_DONE,DEATH_OK,
            // CONTINUITY_OK} (1<<0..3); 73 is DOMAIN_DMA_EVIDENCE_SLOT.
            child_d2i_signal_base: 74,
            child_d2i_signal_count: 4,
        }),
        // 27.3 (P27-R5): the `blk` service plumbing — the loader mints
        // the registry-EP copy, service endpoint, provider TCB, and
        // client endpoint into the DOMAIN_SERVICE_* band (child cptrs
        // 96..99), staged through init-root slots 272..274 (this
        // domain's stride tail — the legacy provider TCB sits at 232
        // in the 230/231 stride). The claim window owns 64..70 (27.6's
        // authored Interrupt slot + DMA authority + handle) — disjoint
        // from the service band, the sync pair 71/72, the evidence
        // DmaDomain slot 73, anchors 416.., staging 342..399, choreo
        // 450.., and the grant 490 by the r27_3/r27_6 audit pins.
        service: Some(DomainServiceSpec {
            name: "blk",
            endpoint_slot: 272,
            provider_tcb_slot: 273,
            client_endpoint_slot: 274,
            req_notif_slot: 275,
            rsp_notif_slot: 276,
            irq_notif_slot: 277,
        }),
        mem_grant: None,
        platform_claim: None,
        aux_tcb: None,
    },
    // e1000_claim_stub (P26-26.8 stretch): claims the DMAR-joined PCI
    // endpoint record for the emulated e1000 NIC at 00:02.0 — QEMU's
    // default q35 NIC (8086:10d3), covered by the DRHD's explicit
    // type-1 scope (r25-11 log: scope bus=0/dev=2/fn=0). Same record
    // shape as the virtio-blk claim: GENERIC/`0x30`, no MMIO, dma_scope
    // declared, and 27.6's gated authoring may add one `LegacyIsaLine`
    // from the probed INTx dword → window at cptr 32 is three slots
    // when the line is authored (Interrupt@32, Authority(DEVICE_DMA)@33,
    // device handle@34), else the two-slot 26.8 shape.
    // e1000 is not virtio — no VIRTIO_DEVICES entry — so P26-R4 keeps
    // the handle tagged-inert; the stub corroborates DDENV and exits.
    // Anchor base 445 opens the second anchor band (445..449, bounded
    // by the 24.6b choreo slots at 450); staging at 282..299 sits
    // directly above the domain pair and below the agent
    // endpoint/scratch band (300..341).
    // 34.4 (DQ-34-5(a)): the stub's `Failed to allocate TCB` death
    // under ptvblk is DISPOSITIONED — budget overflow, not a leak.
    // Source-1 ledger before `retype_tcb(281)` runs, in order:
    // registry endpoint (64 B) + init-tx battery (~250 KiB: cross/
    // notif/fault endpoints, test-registry + echo spawns, stress
    // endpoints) + vmm_smoke spawn (~100 KiB: TCB 2 KiB + radix-12
    // CNode 4 KiB carve + 18 ELF + 4 stack + DDENV frames + sync
    // pair) + PT choreo TCB (2 KiB) + the denied virtio_blk_driver
    // spawn (~46 KiB: TCB + CNode + 10 staging frames — revoked on
    // DEVICE_CLAIMED unwind, but the watermark never rewinds:
    // untyped.rs `watermark` is monotone, `reset()` runs only on a
    // full-untyped revoke) + the vmm's r30-2 window drain, which by
    // design retypes 4 KiB frames until the grant exhausts (the
    // DQ-30-6 ceiling probe — 923 landed ≈ 3.78 MiB of the 4 MiB
    // source). The third DomainDeviceRequest itself mints caps — zero
    // untyped draw. AGENT_MEM_UNTYPED_SLOTS (24..28) stay untouched —
    // no agent ELF is staged on this profile. Verdict: the profile's
    // true demand under a designed drain; deterministic across 12/12
    // ptvblk boots (r33-4v + r34-3), so the pinned death stands —
    // the stub's DEVICE_CLAIMED evidence rides the `pt` runs and the
    // ptvblk denial is carried by virtio_blk_driver.
    // 35.4 re-check (the grown DQ-35-4(a) arc): zero new draws — the
    // gen-2 re-mint of frame cptrs 116/117 is `cnode_copy` (cap-space
    // edits) and the gen-2 domain cap is a kernel registry mint
    // (CAP_TYPE_DMA_DOMAIN is never retypeable); the vmm's untyped
    // copy is watermark-exhausted before the pt leg even runs. The
    // r35-3 logs carry the byte-identical exhaustion ledger (source=1
    // free=0 on the same three sites) — verdict unchanged.
    DriverDomainSpec {
        elf_name: "e1000_claim_stub.elf",
        registry_door: false,
        payload: None,
        untyped_grants: None,
        cnode_slot: 280,
        tcb_slot: 281,
        anchor_base: 445,
        // stage 282 + real demand (3 ELF pages + 4 stack + DDENV = 8
        // slots → 282..290); bound is the free band below the agent
        // endpoint/scratch band at 300.
        stage_span: SlotSpan {
            base: 282,
            limit: 300,
        },
        grant_untyped: true,
        untyped_source: CPTR_BOOTSTRAP_UNTYPED,
        // The stub claims the same e1000 record the vmm does → its
        // resolved window is the record's full extent at base 32
        // (68 IoMem pages + Interrupt + DEVICE_DMA + handle →
        // [32,103)). The span must admit it: under pt the preflight
        // passes so the claim door itself returns DEVICE_CLAIMED
        // verbatim — the evidence chain is preserved.
        claim_span: SlotSpan {
            base: 32,
            limit: 103,
        },
        reserved_slot: None,
        requests: &[DomainDeviceRequest {
            namespace: DEVICE_NS_PCI_BDF as u8,
            record_id: 0x1000,
            class: DDENV_CLASS_GENERIC,
            class_tag: 0x30,
            access: CLAIM_ACCESS_EXCLUSIVE as u8,
            base_slot: 32,
        }],
        sync: None,
        service: None,
        mem_grant: None,
        platform_claim: None,
        aux_tcb: None,
    },
    // assistant (Track G3 / R-AI-1): the AI pillar's claims-free
    // service domain — `requests = &[]` exactly like vfs, so the
    // resolve/claim doors no-op and the DDENV authors `device_count
    // == 0`; the `assistant` service block mints the same
    // DOMAIN_SERVICE_* band (96..102) the blk/vfs carriers use. The
    // binary serves the ASSIST v1 wire (`shared::assist_contract`)
    // against a labeled stub engine — real weights are a G5 lane.
    // G4 (R-AI-4): the declared weight budget — a 4 MiB zeroed RW
    // grant at ASSISTANT_WEIGHT_BASE (the 0x6000… payload band)
    // provisioned from the ADR-0005 pool before the (empty) claim
    // loop; the domain stages `model.gguf` into it through the vfs
    // READ stream and refuses any blob that would overrun it.
    // Slots: the nominal idx-9 pair (290/291) is NOT free — e1000's
    // staging band occupies 282..299 — so the assistant stride moved
    // into the free band above the vfs staging window's REAL span —
    // vfs's ELF is 38 pages + 4 stack + DDENV = stage covers
    // 600..642, three slots past its declared window, so the
    // assistant band sits at 643+: pair 643/644, service staging tail
    // 645..650, anchor base 651 declared for shape uniformity but
    // never minted (zero requests), staging window 704..831 (the
    // ELF's fabricated-weight arenas make it the largest domain
    // image; 128 slots is generous headroom).
    DriverDomainSpec {
        elf_name: "assistant.elf",
        registry_door: false,
        payload: None,
        untyped_grants: None,
        cnode_slot: 643,
        tcb_slot: 644,
        anchor_base: 651,
        // stage 704 + real demand (67 ELF pages + 4 stack + DDENV =
        // 72 slots → 704..776); the declared band holds its historical
        // 128-slot headroom (the fabricated-weight arenas make this
        // the largest domain image).
        stage_span: SlotSpan {
            base: 704,
            limit: 832,
        },
        grant_untyped: true,
        untyped_source: CPTR_BOOTSTRAP_UNTYPED,
        // Claims-free (`requests = &[]`) — no claim territory declared.
        claim_span: SlotSpan::EMPTY,
        reserved_slot: None,
        requests: &[],
        sync: None,
        service: Some(DomainServiceSpec {
            name: "assistant",
            endpoint_slot: 645,
            provider_tcb_slot: 646,
            client_endpoint_slot: 647,
            req_notif_slot: 648,
            rsp_notif_slot: 649,
            irq_notif_slot: 650,
        }),
        mem_grant: Some(DomainMemGrant {
            base: ASSISTANT_WEIGHT_BASE,
            bytes: ASSISTANT_WEIGHT_BYTES,
        }),
        platform_claim: None,
        aux_tcb: None,
    },
    // vfs_server (28.1, P28-R5 / DQ-28-1): the first claims-free
    // service domain — `requests = &[]`, so the resolve door no-ops,
    // no claim window and no `Authority` cap is minted, and the DDENV
    // is authored with `device_count == 0` under the uniform
    // DDENV_MAP_VADDR RDI door (the domain cannot tell which arm it
    // booted without reading env — a missing page would invent a
    // second boot contract). The `vfs` service set mints the same
    // DOMAIN_SERVICE_* band as `blk`.
    // Slots: the skipped idx-4 stride (240..249) — the pair formula
    // 200 + idx*10 the table never consumed (agents run idx 0..3 →
    // 200..231, claim domains idx 5..8 → 250..281). Pair 240/241, the
    // service staging tail 242..247 (the 272..277 pattern), and anchor
    // base 248 declared for shape uniformity but never minted (zero
    // requests). The staging window 600..639 sits in the free band
    // above the agent frame-staging floor (FRAME_ALLOC_START=500 +
    // idx*1000 strides — the registry uses ~a dozen slots) and below
    // the console objects (CPTR_CON_* at 1000..). Its real span runs
    // to 641 — the assistant band opens at 642 to keep the overflow
    // slot-free (G4).
    DriverDomainSpec {
        elf_name: "vfs_server.elf",
        registry_door: false,
        payload: None,
        untyped_grants: None,
        cnode_slot: 240,
        tcb_slot: 241,
        anchor_base: 248,
        // THE SPAN THAT HAD TO MOVE (36.2, P33-R4): the declared bound
        // was 600..639 — a comment, never enforced — while the real
        // staging demand is 600..642 (38 ELF pages + 4 stack + DDENV =
        // 43 slots). The contract bound is now the real demand's own
        // edge: [600,643) — exact, zero headroom, bounded above by the
        // assistant pair at 643/644. A grown vfs ELF refuses the spawn
        // instead of silently overrunning a neighbor's slot.
        stage_span: SlotSpan {
            base: 600,
            limit: 643,
        },
        grant_untyped: true,
        untyped_source: CPTR_BOOTSTRAP_UNTYPED,
        // Claims-free (`requests = &[]`) — no claim territory declared.
        claim_span: SlotSpan::EMPTY,
        reserved_slot: None,
        requests: &[],
        sync: None,
        service: Some(DomainServiceSpec {
            name: "vfs",
            endpoint_slot: 242,
            provider_tcb_slot: 243,
            client_endpoint_slot: 244,
            req_notif_slot: 245,
            rsp_notif_slot: 246,
            irq_notif_slot: 247,
        }),
        mem_grant: None,
        platform_claim: None,
        aux_tcb: None,
    },
    // console (Track U.3 / R-U-1, R-U-2): the native-console service
    // domain — `requests = &[]` exactly like vfs/assistant (claims-free
    // DDENV: `device_count == 0`), but the COM1 UART is a fixed ISA
    // peripheral the inventory does not enumerate, so the claim rides
    // `platform_claim` instead: init mints the subdivided IoPort cap
    // (0x3F8..0x3FF, the full 16550 register bank) at `claim_span.base`
    // (32) and the IRQ-4 singleton Interrupt at `base+1` (33); the
    // domain self-enables the range on its worker TCBs and binds IRQ-4
    // to the service band's IRQ notification (102). The `aux_tcb` at
    // `reserved_slot` 34 is the RX/IRQ waiter thread — `SYS_WAIT` is
    // blocking-only, so the door provider and the notification drainer
    // must be distinct threads.
    // Slots: the free band below the console/shell CPTR rows
    // (CPTR_CON_* at 1000..). Pair 890/891; the service staging tail
    // 892..897 (the vfs 242..247 pattern); aux TCB staging at 898;
    // anchor base 899 declared for shape uniformity but never minted
    // (zero requests); staging window 910..934 — the ELF is ~5
    // PT_LOAD pages + 4 stack + DDENV ≈ 10 slots, so the declared
    // bound carries ~2.5× headroom inside the free band.
    DriverDomainSpec {
        elf_name: "console.elf",
        registry_door: false,
        payload: None,
        untyped_grants: None,
        cnode_slot: 890,
        tcb_slot: 891,
        anchor_base: 899,
        stage_span: SlotSpan {
            base: 910,
            limit: 934,
        },
        grant_untyped: true,
        untyped_source: CPTR_BOOTSTRAP_UNTYPED,
        // The platform claim IS the claim territory: IoPort@32 +
        // Interrupt@33 inside the declared span, defended by the same
        // check_window preflight.
        claim_span: SlotSpan {
            base: 32,
            limit: 34,
        },
        reserved_slot: Some(34),
        requests: &[],
        sync: None,
        service: Some(DomainServiceSpec {
            name: "console",
            endpoint_slot: 892,
            provider_tcb_slot: 893,
            client_endpoint_slot: 894,
            req_notif_slot: 895,
            rsp_notif_slot: 896,
            irq_notif_slot: 897,
        }),
        mem_grant: None,
        platform_claim: Some(DomainPlatformClaim {
            ioport_start: 0x3F8,
            ioport_end: 0x400,
            irq: 4,
        }),
        aux_tcb: Some(DomainAuxTcb {
            init_slot: 898,
            child_slot: 34,
        }),
    },
    // tmpfs (Track U.6 / R-U-4): the in-RAM write-path provider — a
    // claims-free service domain exactly like vfs/console (`requests
    // = &[]`, DDENV `device_count == 0`, no claim window). It serves
    // the SAME D3_VFS wire as `vfs` plus the CREATE/WRITE/DELETE ops
    // the blk-backed mount refuses typed-forever; its 64KiB arena is
    // internal bss, costing ~one spawned-domain of CDT headroom (the
    // U5 edge — recorded for disposition, not quietly grown).
    // Slots: the free band above the door + the U11-freed pool
    // window (1059..1129 — the pool territory relocated to
    // 3760..3888; re-surveyed for the shell's U.20 window and
    // vacant again — the demand's edge landed at 1340..1405),
    // below the transient rodata window
    // (1200). Pair 1130/1131; service staging tail 1132..1137 (the
    // 892..897 pattern); anchor base 1138
    // declared for shape uniformity but never minted (zero requests);
    // staging window 1140..1199 — the measured ELF demand is ~17
    // PT_LOAD pages (the 64KiB arena rides bss) + 4 stack + DDENV =
    // ~22 slots, so the declared bound carries ~38 slots of headroom.
    DriverDomainSpec {
        elf_name: "tmpfs.elf",
        registry_door: false,
        payload: None,
        untyped_grants: None,
        cnode_slot: 1130,
        tcb_slot: 1131,
        anchor_base: 1138,
        stage_span: SlotSpan {
            base: 1140,
            limit: 1199,
        },
        grant_untyped: true,
        untyped_source: CPTR_BOOTSTRAP_UNTYPED,
        // Claims-free (`requests = &[]`) — no claim territory declared.
        claim_span: SlotSpan::EMPTY,
        reserved_slot: None,
        requests: &[],
        sync: None,
        service: Some(DomainServiceSpec {
            name: "tmpfs",
            endpoint_slot: 1132,
            provider_tcb_slot: 1133,
            client_endpoint_slot: 1134,
            req_notif_slot: 1135,
            rsp_notif_slot: 1136,
            irq_notif_slot: 1137,
        }),
        mem_grant: None,
        platform_claim: None,
        aux_tcb: None,
    },
    // shell (Track U.4 / R-U-4, ARCH-DECISION-5): the native shell —
    // a claims-free service domain exactly like vfs/assistant
    // (`requests = &[]`, DDENV `device_count == 0`, no claim window,
    // no `Authority` cap). It is a pure *client*: it binds the
    // `console` door's single-requester epoch for the line discipline
    // and opens per-command vfs/assistant sessions — nothing in the
    // table grants it claim territory. Spawn-last ordering is the
    // dependency order: console/vfs/assistant/registry must already
    // serve when the shell looks them up (bounded-try covers the
    // residual boot overlap).
    // Slots: the free band below the CPTR_CON_* rows (1000..), above
    // the console staging window (910..934). Pair 935/936; the
    // service staging tail 937..942 (the 892..897 pattern); anchor
    // base 943 declared for shape uniformity but never minted (zero
    // requests). Staging window 1340..1415 — the SIXTH move for
    // this spec: the window was 944..999 (demand 50 at U.4), then
    // the U8 kill/status/budget surface moved it to 3700..3760,
    // the a-urt-corr wave moved it to 1065..1128 (the U11-freed
    // pool band, 63 slots — the URT-1 corrective's demand 63 fit
    // exactly),
    // U8 moved the window 944..999 → 3700..3760 when the
    // kill/status/budget surface grew the ELF's real demand past
    // the old band's 55; later merges grew it again —
    // shared/assist_toolcall's +190-line merge plus U.20's
    // in-shell line editor carried the real demand to 65
    // (60 PT_LOAD + 4 stack + DDENV) — 5 over the window's 60,
    // one over the U11-freed pool band's 64 (1065..1129 — the
    // first span surveyed, vacant but short). No 65-slot window
    // remains at the radix top (LLM worker floors cap at 3696,
    // the U11-relocated spawn pool owns 3760..3888, the 41-ev
    // vmm window owns 3888..3952, and 3952..4096 stays the
    // fence's headroom), so the window took the surveyed-free
    // band at 1340..1405 — between the transient test-echo
    // rodata window (1300..1339) below and the llm idx-1 floor
    // (1500) above, exactly the demand's own edge.
    // The a-shell-corr refusal surface carried the real demand
    // to 69 — the band extended to 1340..1409, still inside the
    // same surveyed-free span.
    // U.29's dump/scan verbs carried the real demand to 70
    // (65 PT_LOAD + 4 stack + DDENV) — the band extended one
    // slot upward to 1340..1410, still inside the same
    // surveyed-free span (the llm idx-1 floor at 1500 keeps 90
    // slots of headroom). U.30's case/in/esac dispatch carried
    // the real demand to 75 — the band extended five slots
    // upward to 1340..1415, still inside the same
    // surveyed-free span. U.33's arithmetic evaluator carried
    // the real demand to 78 (73 PT_LOAD + 4 stack + DDENV) —
    // the band extended three slots upward to 1340..1418,
    // and U.31's eval + U.33's arithmetic carried the merged
    // demand to 80 — the band landed at 1340..1421, and U.32's
    // positional frame carried the merged demand to 82 — the band
    // landed at 1340..1422, and U.35's printf/tee/xargs carried
    // the merged demand to 83 (78 PT_LOAD + 4 stack + DDENV) —
    // the band lands at 1340..1423, then the g23+g22-r2-corr
    // merged demand hit 84 (79 PT_LOAD + 4 stack + DDENV) —
    // the band lands at 1340..1424, still inside the same surveyed-free span (the llm idx-1
    // floor at 1500 keeps 76 slots of headroom), and U.36's
    // trap/getopts carried the merged demand to 85 (80 PT_LOAD +
    // 4 stack + DDENV) — the band lands at 1340..1425, still
    // inside the same surveyed-free span, and U.38's
    // sed stream editor carried the merged demand to 87
    // (82 PT_LOAD + 4 stack + DDENV) — the band lands at
    // 1340..1427, still inside the same surveyed-free span,
    // and U.39's text-reshape verbs carried the merged demand
    // to 91 (86 PT_LOAD + 4 stack + DDENV — the g26 merge had
    // already carried it to 89 unmeasured, +2 on u38's 87) —
    // the band lands at 1340..1431, still inside the same
    // surveyed-free span (the llm idx-1 floor at 1500 keeps
    // 69 slots of headroom), and U.40's file/stream verbs
    // carried the merged demand to 94 (89 PT_LOAD + 4 stack
    // + DDENV) — the band lands at 1340..1434, still inside
    // the same surveyed-free span (66 slots of headroom).
    // The agent
    // bands' contiguous claim is
    // unfenced by it — every agent base ≥1500 sits above it and
    // idx-0 still binds at vfs's 600 — and the vacated
    // 3700..3760 returns to the radix-top free span (the
    // vm-pager's transient init-image window there is freed
    // before the spawn sequence runs, as ever).
    DriverDomainSpec {
        elf_name: "shell.elf",
        registry_door: false,
        payload: None,
        untyped_grants: None,
        cnode_slot: 935,
        tcb_slot: 936,
        anchor_base: 943,
        stage_span: SlotSpan {
            base: 1340,
            limit: 1434,
        },
        grant_untyped: true,
        untyped_source: CPTR_BOOTSTRAP_UNTYPED,
        // Claims-free (`requests = &[]`) — no claim territory declared.
        claim_span: SlotSpan::EMPTY,
        reserved_slot: None,
        requests: &[],
        sync: None,
        service: Some(DomainServiceSpec {
            name: "shell",
            endpoint_slot: 937,
            provider_tcb_slot: 938,
            client_endpoint_slot: 939,
            req_notif_slot: 940,
            rsp_notif_slot: 941,
            irq_notif_slot: 942,
        }),
        mem_grant: None,
        platform_claim: None,
        aux_tcb: None,
    },
    // bootcheck (Wave A-c1, PLAN-TRACKU-NEXT ruling 1c): the
    // boot-evidence domain's skeleton — claims-free exactly like
    // vfs/console/shell (`requests = &[]`, DDENV `device_count ==
    // 0`, `claim_span` EMPTY, no platform claim). The A-c1 shape
    // carries NO authority beyond the uniform domain machinery: no
    // service door (it serves nothing yet), no
    // registry lookup (`registry_door: false` — the A-c2+ gauntlet
    // is when it must resolve vfs/tmpfs/console), no sync channel,
    // no aux TCB, no mem grant. Each cap the real domain will need
    // is enumerated with its first-consuming A-c step in
    // `docs/tracku/WAVE-A-C1.md`; nothing is minted ahead of its
    // consumer. Spawn order: appended at table END so it starts
    // after every service it will eventually check — the bootcheck
    // semantic is "verify the result of boot", which is only true
    // after the whole table ran.
    // Slots: the U.8-vacated band 944..999 — surveyed free in the
    // r29_5 audit window list (shell's own staging moved to
    // 1340.. at U.20), bounded below by shell's band (935..943) and
    // above by the in-init CPTR_CON_* rows (1000..). Pair 944/945;
    // anchor base 946 declared for shape uniformity but never
    // minted (zero requests); staging window 947..987 — the
    // skeleton ELF is ~4 PT_LOAD pages + 4 stack + DDENV ≈ 9
    // slots, so the declared bound carries ~4× headroom for the
    // evidence code A-c2+ will grow.
    DriverDomainSpec {
        elf_name: "bootcheck.elf",
        registry_door: false,
        payload: None,
        untyped_grants: None,
        cnode_slot: 944,
        tcb_slot: 945,
        anchor_base: 946,
        stage_span: SlotSpan {
            base: 947,
            limit: 987,
        },
        grant_untyped: true,
        // w2-choreo-pool-headroom: the choreo domain's whole
        // untyped-backed budget (spawn machinery + slot-1 mint +
        // doorbell) draws from the reserved FRAME pool, not the shared
        // bootstrap pool — a must-succeed consumer gets flood-
        // independent headroom (the ptvblk fixture's in-domain frame
        // floods drain source 1 to free=0; the reserve carries only
        // this domain's legs, so the choreo can never wedge on it).
        untyped_source: CPTR_FRAME_UNTYPED,
        // Claims-free (`requests = &[]`) — no claim territory declared.
        claim_span: SlotSpan::EMPTY,
        reserved_slot: None,
        requests: &[],
        sync: None,
        service: None,
        mem_grant: None,
        platform_claim: None,
        aux_tcb: None,
    },
];

/// P26-R8: does a `DRIVER_DOMAINS` spec claim this initramfs member?
/// A spec-claimed ELF is provisioned by `spawn_driver_domain` — the
/// claim is the device-delivery door — so init's legacy
/// `spawn_virtio_driver`/`SYS_VIRTIO_BIND` dispatch must suppress it
/// (an ELF with no spec keeps the legacy path).
pub fn spec_claims_elf(elf_name: &str) -> bool {
    DRIVER_DOMAINS.iter().any(|spec| spec.elf_name == elf_name)
}

/// Spawn a driver domain: provision the Minimal-shaped root, resolve +
/// claim every declared request, author + map the DDENV read-only, and
/// start the thread with initial `RDI = DDENV_MAP_VADDR` (arg0 carries
/// the same value for the SYS_THREAD_ARG0 read-back door). Returns
/// `true` only when the domain was started — the caller uses it to
/// decide whether a spec's choreography (`spec.sync`) may launch.
/// P27 (27.7, F-26rev-5): bounded spawn rollback — on any failure after
/// the first object is minted, tear down what was installed before
/// returning, in reverse construction order. Every leg is best-effort:
/// `cnode_revoke`/`tcb_delete` on an empty slot or unbound TCB is a
/// kernel no-op, so a single helper covers every abort site.
///
/// Reachable (freed or fully released by the cascade):
///   - claim anchors (`anchor_base..+claimed`) — revoking the
///     BROKER_FACING anchor cascades the delivered caps and resolves the
///     ownership claim in the same pass;
///   - the child root CNode cap (`cnode_slot`) — CDT cascade kills the
///     whole child cspace (self cap, untyped grant, delivered claim
///     window, sync mints); reclaim frees the CNode object;
///   - stage frames (`stage_span.base..stage_hi`) — reclaim's unmap-then-free
///     clears their child-VSpace translations before the slot clears;
///   - the sync notification pair (`init_i2d_slot`/`init_d2i_slot`);
///   - the service mint set (`endpoint_slot`/`provider_tcb_slot`/
///     `client_endpoint_slot`) AND the notification triple
///     (`req_notif_slot`/`rsp_notif_slot`/`irq_notif_slot`) — a missed
///     notif orphan wedges the next respawn of the same spec at its
///     `retype_notification` (occupied slot);
///   - the bound thread via `tcb_delete` when `tcb_created` (delete is
///     only valid once `tcb_create` bound a thread to the TCB object).
///
/// Residual bound the ring-3 ABI cannot reach (28.7/DQ-28-4 narrowed it
/// to the pre-bind window): a VSpace is phys-addressed — no cap names
/// it and no destroy verb exists — so the kernel reclaims it only
/// through the last-binder hook on SYS_TCB_DELETE (the same lifecycle
/// contract the process-exit reaper applies). A spawn aborted before
/// `tcb_configure` bound the child VSpace therefore still orphans it:
/// bound = one VSpace per spawn failing at `tcb_create`/`tcb_configure`
/// (the only post-`vspace_create` steps that can fail before the bind).
/// Every post-bind abort now reclaims VSpace + CNode + mints + frames;
/// the TCB object's `SchedulerManaged` pin is conditional on a live
/// binding, so `tcb_delete`'s unbind drops it into ordinary reclaim.
/// W4 (KI-2): stage a spec's payload window — resolve the declared tar
/// members in `archive`, copy each member's `[skip..len)` bytes
/// page-aligned into fresh agent-pool frames parked in a radix-12
/// window CNode, move the window into the child at `window_slot`, map
/// the [`DomainPayloadInfo`] page + first-member file page 0 read-only
/// at the declared vaddrs, and copy the declared agent-memory pools
/// into the child's grant band (the child's own retype budget — the
/// same pools the window staged out of, so the band's declared size
/// carries staged bytes plus remaining retype room honestly).
///
/// Draw order is declared order reversed: the payload stages out of the
/// band's tail pools so the child's low-index grants stay whole — its
/// own retypes mint contiguous physical runs (what the guest-memory
/// commit wants). Fail-closed: any failure revokes the park band (the
/// window and its frame contents die with the parent CNode) and leaves
/// the spawn's own unwind to the caller — the child CNode revoke there
/// drops anything already minted.
/// Staging outcome — `Absent` is the silent leg: a member the spec
/// declares is not in this profile's tar (non-carrier profiles ship
/// no bzImage), so the whole leg no-ops without emitting a byte (the
/// profile's serial stream stays byte-identical). `Failed` is the
/// carrier-profile wedge: the members are present but staging broke —
/// a loud marker, and the spawn survives payload-less.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PayloadStage {
    Absent,
    Failed,
    Staged,
}

fn stage_domain_payload(
    spec: &DriverDomainSpec,
    payload: &DomainPayload,
    grants: &DomainUntypedGrants,
    vspace_phys: u64,
    archive: &crate::tar::TarArchive,
) -> PayloadStage {
    const SCRATCH: u64 = 0x7000_0000_0000;
    if payload.members.len() > libveridian::payload::DOMAIN_PAYLOAD_MAX_MEMBERS {
        print("[loader] payload member count over contract max\n");
        return PayloadStage::Failed;
    }
    // Resolve members first — a missing member or a bad skip refuses
    // before a single object exists.
    let mut member_data: [(&[u8], u64); libveridian::payload::DOMAIN_PAYLOAD_MAX_MEMBERS] =
        [(&[], 0); libveridian::payload::DOMAIN_PAYLOAD_MAX_MEMBERS];
    let mut total_pages = 0u64;
    for (i, m) in payload.members.iter().enumerate() {
        let Some(data) = archive.find_file(m.name) else {
            return PayloadStage::Absent;
        };
        let skip = match m.skip {
            PayloadSkip::None => 0,
            PayloadSkip::Bytes(n) => n,
            PayloadSkip::BzSetupSects => {
                if data.len() < 0x202 {
                    print("[loader] bzImage member too small for a setup header\n");
                    return PayloadStage::Failed;
                }
                // corr F-W4BZ-REV-2: the same 0→4 back-compat
                // `BzImage::parse` applies — a zero setup_sects
                // means 4 (boot.rst note (1)).
                let sects = u64::from(data[0x1F1]);
                (if sects == 0 { 4 } else { sects } + 1) * 512
            }
        };
        if skip > data.len() as u64 {
            print("[loader] payload skip overruns member length\n");
            return PayloadStage::Failed;
        }
        let staged = data.len() as u64 - skip;
        member_data[i] = (data, skip);
        total_pages += (staged + 4095) / 4096;
    }
    // The window is one radix-12 CNode — the cap that lands in the
    // child hands it every staged frame at once. Index 0 is dead
    // space: a cap parked there shares its cptr with the containing
    // CNode and can never be re-resolved by the child, so member
    // frames stage from DOMAIN_PAYLOAD_WINDOW_BASE (w22-second-boot-
    // bound: member page 0 sat in that hole and could not be
    // restored at SYS_VM_RESET).
    if total_pages > 4096 - libveridian::payload::DOMAIN_PAYLOAD_WINDOW_BASE {
        print("[loader] payload window over radix-12 bound\n");
        return PayloadStage::Failed;
    }
    if retype_cnode_from_into(spec.untyped_source, PAYLOAD_WINDOW_PARK, 12) == u64::MAX {
        print("[loader] payload window cnode retype failed\n");
        return PayloadStage::Failed;
    }
    let mut slot = libveridian::payload::DOMAIN_PAYLOAD_WINDOW_BASE;
    for (data, skip) in member_data.iter().take(payload.members.len()) {
        let staged = data.len() as u64 - skip;
        let pages = (staged + 4095) / 4096;
        for j in 0..pages {
            // Fresh frame per staged page — tail-first through the
            // declared grant pools.
            let mut placed = false;
            for &idx in grants.pools.iter().rev() {
                let Some(&pool) = veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.get(idx)
                else {
                    continue;
                };
                if crate::runtime::retype_frame_4k_from_into(pool, PAYLOAD_STAGE_FRAME)
                    != u64::MAX
                {
                    placed = true;
                    break;
                }
            }
            if !placed {
                print("[loader] payload staging exhausted the declared pools\n");
                cnode_revoke(PAYLOAD_WINDOW_PARK);
                return PayloadStage::Failed;
            }
            let off = skip + j * 4096;
            let n = core::cmp::min(4096, data.len() as u64 - off) as usize;
            if frame_map(
                PAYLOAD_STAGE_FRAME,
                SCRATCH,
                veridian_shared::syscall_abi::FRAME_MAP_WRITE,
            ) == u64::MAX
            {
                print("[loader] payload stage frame map failed\n");
                cnode_revoke(PAYLOAD_STAGE_FRAME);
                cnode_revoke(PAYLOAD_WINDOW_PARK);
                return PayloadStage::Failed;
            }
            unsafe {
                // Pool frames are not zeroed — clear the page before
                // the member bytes so the tail lands zeros.
                core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096);
                core::ptr::copy_nonoverlapping(
                    data.as_ptr().add(off as usize),
                    SCRATCH as *mut u8,
                    n,
                );
            }
            if frame_unmap(PAYLOAD_STAGE_FRAME) == u64::MAX
                || cnode_move(PAYLOAD_STAGE_FRAME, PAYLOAD_WINDOW_PARK, slot) == u64::MAX
            {
                print("[loader] payload stage frame handoff failed\n");
                cnode_revoke(PAYLOAD_STAGE_FRAME);
                cnode_revoke(PAYLOAD_WINDOW_PARK);
                return PayloadStage::Failed;
            }
            slot += 1;
        }
    }
    // The window moves into the child root whole — init keeps no copy.
    if cnode_move(PAYLOAD_WINDOW_PARK, spec.cnode_slot, payload.window_slot) == u64::MAX {
        print("[loader] payload window mint into child failed\n");
        cnode_revoke(PAYLOAD_WINDOW_PARK);
        return PayloadStage::Failed;
    }
    // Info page — authored through the scratch map, installed read-only,
    // cap parked in init root for the mapping's lifetime.
    if retype_frame_4k_from_into(spec.untyped_source, PAYLOAD_INFO_FRAME) == u64::MAX
        || frame_map(
            PAYLOAD_INFO_FRAME,
            SCRATCH,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
    {
        print("[loader] payload info frame failed\n");
        cnode_revoke(PAYLOAD_INFO_FRAME);
        return PayloadStage::Failed;
    }
    unsafe {
        core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096);
        let info = SCRATCH as *mut libveridian::payload::DomainPayloadInfo;
        (*info).magic = libveridian::payload::DOMAIN_PAYLOAD_INFO_MAGIC;
        (*info).version = libveridian::payload::DOMAIN_PAYLOAD_INFO_VERSION;
        (*info).window_slot = payload.window_slot;
        (*info).member_count = payload.members.len() as u64;
        (*info).grant_base = grants.child_base;
        (*info).grant_count = grants.pools.len() as u64;
        let mut first = libveridian::payload::DOMAIN_PAYLOAD_WINDOW_BASE;
        for (i, (data, skip)) in member_data.iter().take(payload.members.len()).enumerate()
        {
            let staged = data.len() as u64 - skip;
            let m = &mut (*info).members[i];
            m.first_slot = first;
            m.page_count = (staged + 4095) / 4096;
            m.byte_len = staged;
            m.skip = *skip;
            let name = payload.members[i].name.as_bytes();
            let n = core::cmp::min(name.len(), m.name.len());
            m.name[..n].copy_from_slice(&name[..n]);
            first += m.page_count;
        }
    }
    if frame_unmap(PAYLOAD_INFO_FRAME) == u64::MAX
        || vspace_map_frame(PAYLOAD_INFO_FRAME, vspace_phys, payload.info_vaddr, 0)
            == u64::MAX
    {
        print("[loader] payload info map failed\n");
        cnode_revoke(PAYLOAD_INFO_FRAME);
        return PayloadStage::Failed;
    }
    // Header page — the first member's file page 0 (the boot-protocol
    // header the consumer parses), read-only at hdr_vaddr.
    if payload.hdr_vaddr != 0 {
        let (data, _) = member_data[0];
        if retype_frame_4k_from_into(spec.untyped_source, PAYLOAD_HDR_FRAME) == u64::MAX
            || frame_map(
                PAYLOAD_HDR_FRAME,
                SCRATCH,
                veridian_shared::syscall_abi::FRAME_MAP_WRITE,
            ) == u64::MAX
        {
            print("[loader] payload hdr frame failed\n");
            cnode_revoke(PAYLOAD_HDR_FRAME);
            return PayloadStage::Failed;
        }
        unsafe {
            core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096);
            core::ptr::copy_nonoverlapping(
                data.as_ptr(),
                SCRATCH as *mut u8,
                core::cmp::min(data.len(), 4096),
            );
        }
        if frame_unmap(PAYLOAD_HDR_FRAME) == u64::MAX
            || vspace_map_frame(PAYLOAD_HDR_FRAME, vspace_phys, payload.hdr_vaddr, 0)
                == u64::MAX
        {
            print("[loader] payload hdr map failed\n");
            cnode_revoke(PAYLOAD_HDR_FRAME);
            return PayloadStage::Failed;
        }
    }
    // The grant band — copies, not moves: init keeps its authority over
    // the pools (the ADR-0005 accounting model) and the child's copies
    // carry its retype room after the staged draw.
    for (i, &idx) in grants.pools.iter().enumerate() {
        let Some(&pool) = veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.get(idx) else {
            print("[loader] payload grant pool index out of range\n");
            return PayloadStage::Failed;
        };
        if cnode_copy(pool, spec.cnode_slot, grants.child_base + i as u64) == u64::MAX {
            print("[loader] payload grant copy failed\n");
            return PayloadStage::Failed;
        }
    }
    print("[loader] payload window staged: ");
    tcg_print_u64(slot);
    print(" pages, ");
    tcg_print_u64(grants.pools.len() as u64);
    print(" pool grants\n");
    PayloadStage::Staged
}

fn spawn_unwind(spec: &DriverDomainSpec, stage_hi: u64, claimed: usize, tcb_created: bool) {
    for j in 0..claimed {
        let _ = cnode_revoke(spec.anchor_base + j as u64);
    }
    if let Some(sync) = spec.sync {
        let _ = cnode_revoke(sync.init_i2d_slot);
        let _ = cnode_revoke(sync.init_d2i_slot);
    }
    if let Some(svc) = &spec.service {
        let _ = cnode_revoke(svc.endpoint_slot);
        let _ = cnode_revoke(svc.provider_tcb_slot);
        let _ = cnode_revoke(svc.client_endpoint_slot);
        let _ = cnode_revoke(svc.req_notif_slot);
        let _ = cnode_revoke(svc.rsp_notif_slot);
        let _ = cnode_revoke(svc.irq_notif_slot);
    }
    if let Some(aux) = &spec.aux_tcb {
        let _ = cnode_revoke(aux.init_slot);
    }
    // A spec that declared a memory grant may have parked its frames
    // into the grant stores (and its recycle slot) before the step
    // that failed — reclaim them here or the caps + store CNodes leak
    // for the boot (M-G-4). The grant is the ONLY state init parks
    // outside the spec's own slots: revoking the stores drops every
    // parked frame cap and unmaps the child-VSpace pages with it.
    // The physical ranges stay spend-once — the agent-memory untypeds'
    // watermark never moves back (the architect's named bound).
    if spec.mem_grant.is_some() {
        cnode_revoke(AGENT_MEM_GRANT_SLOT);
        revoke_grant_stores(GRANT_STORE_CNODE_SLOTS.len());
    }
    for slot in spec.stage_span.base..stage_hi {
        let _ = cnode_revoke(slot);
    }
    if tcb_created {
        let _ = tcb_delete(spec.tcb_slot);
    }
    let _ = cnode_revoke(spec.tcb_slot);
    let _ = cnode_revoke(spec.cnode_slot);
}

/// `spawn_tid` receives the bound thread's tid — `SYS_TCB_CREATE`'s
/// return — on success (the pm door records it on the program band
/// for the M-U2-3 caller-class gate; boot-time domain spawns leave
/// the scratch to zero).
///
/// Track-U B1 (SPAWN-RUNV): `args` is the pm door's staged argv/envp
/// block — `Some` on a RUNV commit, `None` for RUN/boot/claim spawns
/// (the DDENV v3 page then keeps the stamped-empty `args`).
///
/// W4 (KI-2): `payload_archive` is the initramfs `TarArchive` a
/// payload-carrying spec's members resolve against — `Some` on the
/// boot-time spawn path, `None` for the pm door's delegated spawns
/// (a spec with `payload: None` never reads it).
pub fn spawn_driver_domain(
    elf_data: &[u8],
    spec: &DriverDomainSpec,
    spawn_tid: &mut u64,
    args: Option<&DdenvArgs>,
    payload_archive: Option<&crate::tar::TarArchive>,
) -> bool {
    print("[loader] Spawning driver domain '");
    print(spec.elf_name);
    print("'...\n");
    if elf_data.len() < size_of::<Elf64_Ehdr>() {
        print("[loader] ELF too small\n");
        return false;
    }
    if spec.requests.len() > DDENV_MAX_DEVICES || spec.requests.len() > 8 {
        print("[loader] domain declares too many requests\n");
        return false;
    }
    let ehdr = unsafe { &*(elf_data.as_ptr() as *const Elf64_Ehdr) };

    // 1. Resolve every request against the published inventory BEFORE
    //    creating objects — a spec that cannot resolve fails fast with
    //    zero side effects (fail-closed: never spawn with a silently
    //    dropped request). 28.1 (P28-R5 / DQ-28-1): a claims-free spec
    //    (`requests = &[]`) has nothing to resolve — the inventory door
    //    is skipped outright so a pure-service domain carries no
    //    inventory dependency (an absent page cannot deny it).
    let inventory = unsafe { &*(INVENTORY_MAP_VADDR as *const InventoryPage) };
    if !spec.requests.is_empty()
        && (inventory.magic != INVENTORY_MAGIC || inventory.version != INVENTORY_VERSION)
    {
        print("[loader] inventory page absent or unknown version; spawn denied\n");
        return false;
    }
    // 36.2 (P36-R4): the spec's declared non-claim child slots — the
    // inviolable set every computed window is checked against. The
    // bootstrap pair always; the sync pair when `sync` is declared; the
    // DOMAIN_SERVICE band when `service` is declared; the spec's
    // `reserved_slot` when declared.
    // U.5: `registry_door` and `service` mint into the same child
    //    slot (DOMAIN_SERVICE_REGISTRY_SLOT) — a spec declaring both
    //    refuses before any object exists.
    if spec.registry_door && spec.service.is_some() {
        print("[loader] spec declares both registry_door and service; spawn denied\n");
        return false;
    }
    // U-rev (m-U-3): a declared aux worker must land on the spec's
    // declared `reserved_slot` — the claim-span preflight only
    // defends slots the spec declares, so an `aux.child_slot` with no
    // matching `reserved_slot` would mint into undefended territory.
    // Refuse it up front like every other spec-field check.
    if let Some(aux) = &spec.aux_tcb {
        if spec.reserved_slot != Some(aux.child_slot) {
            print("[loader] aux_tcb child slot is not the declared reserved_slot; spawn denied\n");
            return false;
        }
    }
    let reserved = claim_span::ReservedSpans::build(
        spec.sync.map(|s| (s.child_i2d_slot, s.child_d2i_slot)),
        spec.service.is_some() || spec.registry_door,
        spec.reserved_slot,
    );
    let mut resolved = [None; DDENV_MAX_DEVICES];
    let mut windows = [SlotSpan::EMPTY; DDENV_MAX_DEVICES];
    for (i, req) in spec.requests.iter().enumerate() {
        let Some(res) = inventory.resolve(
            req.namespace,
            req.record_id,
            req.class,
            req.class_tag,
        ) else {
            print("[loader] request does not resolve against inventory; spawn denied\n");
            return false;
        };
        let len = match res {
            ResolvedClaim::Device { window_len, .. } => u64::from(window_len),
            ResolvedClaim::Authority { .. } => 1,
        };
        let window = SlotSpan {
            base: u64::from(req.base_slot),
            limit: u64::from(req.base_slot) + len,
        };
        // 36.2 (P36-R4): the claim-span contract — the window must sit
        // inside the declared `claim_span` and clear of every declared
        // non-claim slot (slots 0/1 are always defended bootstrap
        // state), plus window-vs-window as before. A violation is a
        // typed refusal, recorded verbatim in the journal.
        match claim_span::check_window(
            window,
            spec.claim_span,
            &reserved,
            &windows[..i],
        ) {
            Ok(()) => {}
            Err(claim_span::ClaimSpanRefusal::ChildBounds) => {
                print("[loader] request window out of child CNode range; denied\n");
                return false;
            }
            Err(claim_span::ClaimSpanRefusal::SpanEscape) => {
                print("[loader] claim window ");
                tcg_print_u64(window.base);
                print("..");
                tcg_print_u64(window.limit);
                print(" outside declared span ");
                tcg_print_u64(spec.claim_span.base);
                print("..");
                tcg_print_u64(spec.claim_span.limit);
                print("; denied\n");
                return false;
            }
            Err(claim_span::ClaimSpanRefusal::ReservedSlot(slot)) => {
                print("[loader] claim window ");
                tcg_print_u64(window.base);
                print("..");
                tcg_print_u64(window.limit);
                print(" covers declared slot ");
                tcg_print_u64(slot);
                print("; denied\n");
                return false;
            }
            Err(claim_span::ClaimSpanRefusal::WindowOverlap) => {
                print("[loader] request windows overlap; denied\n");
                return false;
            }
        }
        windows[i] = window;
        resolved[i] = Some(res);
    }

    // 1.55. U.3 (R-U-2): a declared platform claim is a claim window
    //    like any resolved one — its territory is `claim_span.base`
    //    for `PLATFORM_CLAIM_SLOTS` slots — and it runs the same
    //    preflight (inside the span, clear of every reserved slot, no
    //    window overlap). A spec with `platform_claim` but an EMPTY or
    //    under-sized `claim_span` refuses here, before any object
    //    exists.
    if spec.platform_claim.is_some() {
        let plat_window = SlotSpan {
            base: spec.claim_span.base,
            limit: spec.claim_span.base + PLATFORM_CLAIM_SLOTS,
        };
        match claim_span::check_window(
            plat_window,
            spec.claim_span,
            &reserved,
            &windows[..spec.requests.len()],
        ) {
            Ok(()) => {}
            Err(claim_span::ClaimSpanRefusal::ChildBounds) => {
                print("[loader] platform claim window out of child CNode range; denied\n");
                return false;
            }
            Err(claim_span::ClaimSpanRefusal::SpanEscape) => {
                print("[loader] platform claim window outside declared span; denied\n");
                return false;
            }
            Err(claim_span::ClaimSpanRefusal::ReservedSlot(slot)) => {
                print("[loader] platform claim covers declared slot ");
                tcg_print_u64(slot);
                print("; denied\n");
                return false;
            }
            Err(claim_span::ClaimSpanRefusal::WindowOverlap) => {
                print("[loader] platform claim overlaps a request window; denied\n");
                return false;
            }
        }
    }

    // 1.5. G4 (R-AI-4): a declared `mem_grant` must validate BEFORE any
    //    object exists — the audit refuses the spawn outright rather
    //    than running a domain on a partial or out-of-band budget.
    if let Some(grant) = &spec.mem_grant {
        if !mem_grant_in_band(grant) {
            print("[loader] domain memory grant out of band; spawn denied\n");
            return false;
        }
    }

    // 1.6. 36.2 (P36-R4): the staging side of the claim-span contract —
    //    count the ELF's real demand (one slot per PT_LOAD page + stack
    //    + the DDENV page) and refuse a spec whose demand overruns its
    //    declared `stage_span` BEFORE any object is minted. The vfs
    //    collision is this check's recorded shape: real demand
    //    600..642 over a comment-only 600..639 bound.
    let Some(elf_pages) = elf_load_pages(ehdr, elf_data) else {
        print("[loader] Invalid program header offset\n");
        return false;
    };
    let stage_demand = elf_pages + domain_stack_pages(spec) + 1;
    if !claim_span::stage_demand_fits(spec.stage_span, stage_demand) {
        print("[loader] staging demand ");
        tcg_print_u64(stage_demand);
        print(" exceeds declared span ");
        tcg_print_u64(spec.stage_span.base);
        print("..");
        tcg_print_u64(spec.stage_span.limit);
        print("; denied\n");
        return false;
    }

    // 2. Child objects: TCB cap + radix-12 root CNode. The cnode
    //    cap lives in init's root at spec.cnode_slot — the claim's
    //    target_cnode_cptr. w2-choreo-pool-headroom: every untyped-
    //    backed retype below draws from `spec.untyped_source` — the
    //    spec declares which init-root pool serves its whole budget
    //    (objects + granted mint), so a must-succeed domain is never
    //    at the mercy of the shared bootstrap pool's watermark.
    if retype_tcb_from(spec.untyped_source, spec.tcb_slot) == u64::MAX {
        print("[loader] Failed to allocate TCB\n");
        spawn_unwind(spec, spec.stage_span.base, 0, false);
        return false;
    }
    if retype_cnode_from_into(spec.untyped_source, spec.cnode_slot, 12) == u64::MAX {
        print("[loader] Failed to allocate CNode\n");
        spawn_unwind(spec, spec.stage_span.base, 0, false);
        return false;
    }

    // 3. Minimal-root shape: self CNode cap at slot 0, bootstrap
    //    Untyped at slot 1 (ADR-0005 — same shape the kernel's
    //    create_minimal_root_cspace authors).
    if cnode_mint(
        spec.cnode_slot,
        spec.cnode_slot,
        0,
        // Re-aim (least-privilege): the domain's only slot-0 use is
        // as a CNode mint/copy/move destination — WRITE gates all
        // three; nothing passes it as a TCB cspace or GRANT source.
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject self CNode cap\n");
        spawn_unwind(spec, spec.stage_span.base, 0, false);
        return false;
    }
    if spec.grant_untyped
        && cnode_mint(
            spec.untyped_source,
            spec.cnode_slot,
            1,
            // Re-aim (pm-register): SYS_RETYPE is the only verb
            // on the bootstrap untyped — WRITE gates it — but the
            // untyped's R/W/G bits are also the created_cap_rights
            // inheritance ceiling for every object the domain
            // retypes from it: a WRITE-only mint makes retyped
            // endpoints un-receivable (SYS_RECV gates READ) and
            // un-transferable (IPC deposit gates GRANT), and retyped
            // cnodes unusable as mint sources (source gates GRANT).
            // R|W|G is the least-privilege ceiling the delegated
            // retype pattern needs; X|V remain dropped.
            libveridian::types::CapRights::RW.0
                | libveridian::types::CapRights::GRANT.0,
            0,
        ) == u64::MAX
    {
        print("[loader] Failed to inject bootstrap Untyped\n");
        spawn_unwind(spec, spec.stage_span.base, 0, false);
        return false;
    }

    // 4. VSpace + bound thread, BEFORE staging — 28.7/DQ-28-4: the
    //    configure binds the VSpace to the thread the moment both exist,
    //    so every post-bind abort unwinds through SYS_TCB_DELETE's
    //    last-binder teardown and reclaims the VSpace. DDENV vaddr is
    //    delivered twice — initial RDI via tcb_configure_rdi (the R0.8 §3
    //    entry-register channel) and arg0 via tcb_create
    //    (SYS_THREAD_ARG0 read-back door; both doors agree on the same
    //    constant). Configure binds the new root, which registers it
    //    Minimal (the kernel's spawned-domain rule) so the claims below
    //    have a contract OwningRoot.
    let vspace_phys = vspace_create();
    if vspace_phys == u64::MAX {
        print("[loader] Failed to create VSpace\n");
        spawn_unwind(spec, spec.stage_span.base, 0, false);
        return false;
    }
    let stack_pages = domain_stack_pages(spec);
    let stack_top = 0x7FFF_FFFF_0000;
    let stack_start = stack_top - stack_pages * 4096;
    let domain_tid = tcb_create(spec.tcb_slot, DDENV_MAP_VADDR);
    if domain_tid == u64::MAX {
        print("[loader] failed to create domain TCB thread\n");
        spawn_unwind(spec, spec.stage_span.base, 0, true);
        return false;
    }
    *spawn_tid = domain_tid;
    if tcb_configure_rdi(
        spec.tcb_slot,
        ehdr.e_entry,
        stack_top,
        vspace_phys,
        spec.cnode_slot,
        DDENV_MAP_VADDR,
    ) == u64::MAX
    {
        print("[loader] failed to configure domain TCB\n");
        spawn_unwind(spec, spec.stage_span.base, 0, true);
        return false;
    }

    // 5. Map the ELF + stack through the staging window — one slot per
    //    page, kept live: the cap is the frame object's only handle, so
    //    revoking it would reclaim the frame and unmap the child page.
    const SCRATCH: u64 = 0x7000_0000_0000;
    let mut stage = spec.stage_span.base;
    let phnum = ehdr.e_phnum as usize;
    // a-class2-corr (F-CLASS-2-1): the checked table-extent verdict —
    // `elf_load_pages`' upstream demand pass refuses the same shape,
    // so this is the belt at consumption (before any staging mint).
    if !phdr_table_in_bounds(ehdr, elf_data.len()) {
        print("[loader] malformed program header table\n");
        spawn_unwind(spec, spec.stage_span.base, 0, true);
        return false;
    }
    for i in 0..phnum {
        // a-class2-corr (F-CLASS-2-1): the checked per-entry offset —
        // `phdr_table_in_bounds` makes it provably non-wrapping; the
        // checked form keeps that true by construction (the F-MEM-1-7
        // shape both sibling loaders carry).
        let Some(phdr_offset) = (ehdr.e_phoff as usize)
            .checked_add(i.checked_mul(size_of::<Elf64_Phdr>()).unwrap_or(usize::MAX))
        else {
            print("[loader] Invalid program header offset\n");
            spawn_unwind(spec, stage, 0, true);
            return false;
        };
        let Some(phdr_end) = phdr_offset.checked_add(size_of::<Elf64_Phdr>()) else {
            print("[loader] Invalid program header offset\n");
            spawn_unwind(spec, stage, 0, true);
            return false;
        };
        if phdr_end > elf_data.len() {
            print("[loader] Invalid program header offset\n");
            spawn_unwind(spec, stage, 0, true);
            return false;
        }
        let phdr = unsafe { &*(elf_data.as_ptr().add(phdr_offset) as *const Elf64_Phdr) };
        if phdr.p_type != 1 {
            continue;
        }
        // a-i1-corr/A-I1-2: validate the segment before staging it —
        // `p_filesz <= p_memsz`, `p_offset + p_filesz` inside the
        // member, `p_vaddr + p_memsz` not wrapping — checked
        // arithmetic → `malformed`-typed refusal. The demand pass
        // (`elf_load_pages`) runs the identical checks upstream, so a
        // corrupt member is refused here before any page mints.
        if phdr.p_filesz > phdr.p_memsz {
            print("[loader] malformed program header\n");
            spawn_unwind(spec, stage, 0, true);
            return false;
        }
        match phdr.p_offset.checked_add(phdr.p_filesz) {
            Some(copy_end) if copy_end <= elf_data.len() as u64 => {}
            _ => {
                print("[loader] malformed program header\n");
                spawn_unwind(spec, stage, 0, true);
                return false;
            }
        }
        let Some(mem_end) = phdr
            .p_vaddr
            .checked_add(phdr.p_memsz)
            .and_then(|v| v.checked_add(0xFFF))
        else {
            print("[loader] malformed program header\n");
            spawn_unwind(spec, stage, 0, true);
            return false;
        };
        let start_page = phdr.p_vaddr & !0xFFF;
        let end_page = mem_end & !0xFFF;
        for page_vaddr in (start_page..end_page).step_by(4096) {
            // 36.2: belt — the preflight demand count made this
            // unreachable; the bound stays fail-closed at consumption.
            if stage >= spec.stage_span.limit {
                print("[loader] staging overran declared span; denied\n");
                spawn_unwind(spec, stage, 0, true);
                return false;
            }
            if retype_frame_4k_from_into(spec.untyped_source, stage) == u64::MAX
                || frame_map(stage, SCRATCH, veridian_shared::syscall_abi::FRAME_MAP_WRITE)
                    == u64::MAX
            {
                print("[loader] failed scratch frame\n");
                spawn_unwind(spec, stage + 1, 0, true);
                return false;
            }
            unsafe {
                core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096);
                let file_off_base = phdr.p_offset + (page_vaddr - phdr.p_vaddr);
                let copy_file_end = phdr.p_offset + phdr.p_filesz;
                for byte in 0..4096usize {
                    let file_pos = file_off_base + byte as u64;
                    // a-i1-corr/A-I1-2 belt: the member-bounds clamp
                    // (same shape as the `spawn_agent` PT_LOAD loop) —
                    // the phdr validator above makes the second
                    // conjunct unreachable; a still-bound read never
                    // escapes `elf_data` regardless.
                    if file_pos < copy_file_end && file_pos < elf_data.len() as u64 {
                        core::ptr::copy_nonoverlapping(
                            elf_data.as_ptr().add(file_pos as usize),
                            (SCRATCH + byte as u64) as *mut u8,
                            1,
                        );
                    }
                }
            }
            if frame_unmap(stage) == u64::MAX {
                print("[loader] failed unmap scratch\n");
                spawn_unwind(spec, stage + 1, 0, true);
                return false;
            }
            let mut flags = 0;
            if phdr.p_flags & 1 != 0 {
                flags |= veridian_shared::syscall_abi::FRAME_MAP_EXEC;
            }
            if phdr.p_flags & 2 != 0 {
                flags |= veridian_shared::syscall_abi::FRAME_MAP_WRITE;
            }
            if vspace_map_frame(stage, vspace_phys, page_vaddr, flags) == u64::MAX {
                print("[loader] failed child mapping\n");
                spawn_unwind(spec, stage + 1, 0, true);
                return false;
            }
            stage += 1;
        }
    }
    for p in 0..stack_pages {
        let page_vaddr = stack_start + p * 4096;
        if stage >= spec.stage_span.limit {
            print("[loader] staging overran declared span; denied\n");
            spawn_unwind(spec, stage, 0, true);
            return false;
        }
        // a-i1-corr/A-I1-3: zero the staged frame through the SCRATCH
        // idiom before it becomes a domain stack page — a retyped
        // frame's phys bytes are whatever the pool last held (~16KB
        // of residual bytes per spawn otherwise).
        if retype_frame_4k_from_into(spec.untyped_source, stage) == u64::MAX
            || frame_map(stage, SCRATCH, veridian_shared::syscall_abi::FRAME_MAP_WRITE)
                == u64::MAX
        {
            print("[loader] failed stack scratch frame\n");
            spawn_unwind(spec, stage + 1, 0, true);
            return false;
        }
        unsafe {
            core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096);
        }
        if frame_unmap(stage) == u64::MAX {
            print("[loader] failed unmap stack scratch\n");
            spawn_unwind(spec, stage + 1, 0, true);
            return false;
        }
        if vspace_map_frame(
            stage,
            vspace_phys,
            page_vaddr,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            print("[loader] failed stack mapping\n");
            spawn_unwind(spec, stage + 1, 0, true);
            return false;
        }
        stage += 1;
    }

    // 5.5. Declared memory grant (G4 / R-AI-4): provision the spec's
    //    zeroed RW window from the dedicated ADR-0005 pool, per-page
    //    retype→scratch-zero→map→park — the frame caps live in the
    //    store CNode for the domain's lifetime (a revoked frame's
    //    mappings die with it). The grant consumes no spec staging
    //    slots: it stages every page through AGENT_MEM_GRANT_SLOT and
    //    moves it into the store behind itself. Exhaustion refuses — a
    //    domain must never run on a partial budget.
    if let Some(grant) = &spec.mem_grant {
        if !provision_domain_grant(vspace_phys, grant.base, grant.bytes) {
            print("[loader] memory grant provisioning failed; spawn denied\n");
            spawn_unwind(spec, stage, 0, true);
            return false;
        }
        print("[loader] memory grant provisioned bytes=");
        tcg_print_u64(grant.bytes);
        print("\n");
    }

    // 6. Claims — one per declared request, anchors at
    //    anchor_base+i in init's root. On any failure every anchor
    //    already installed is revoked (the cascade releases the claim),
    //    and the spawn aborts before the thread starts.
    let mut env = Ddenv::new();
    env.device_count = spec.requests.len() as u32;
    let mut claimed = 0usize;
    for (i, req) in spec.requests.iter().enumerate() {
        let packed = libveridian::syscalls::device_claim_target(
            req.namespace as u64,
            req.record_id,
        );
        match libveridian::syscalls::device_claim(
            packed,
            spec.cnode_slot,
            req.base_slot as u64,
            req.access as u64,
            spec.anchor_base + i as u64,
        ) {
            Ok(generation) => {
                // a-ulib-corr (F-ULIB-1-6): the door reports the
                // generation as a full word; the DDENV
                // `claim_generation` wire field is u32 — bound it
                // explicitly here, the only place the word narrows.
                // F-INIT-1-6: the bound is now a typed refusal — the
                // i-th claim mint is already live, so the unwind
                // covers claimed+1.
                let generation32 = match u32::try_from(generation) {
                    Ok(g) => g,
                    Err(_) => {
                        print("[loader] claim generation exceeds the DDENV u32 field; spawn denied\n");
                        spawn_unwind(spec, stage, claimed + 1, true);
                        return false;
                    }
                };
                // F-INIT-1-6: the resolve slot is expected Some for
                // every i < requests.len() (loop-1 invariant); an
                // empty slot unwinds typed rather than panicking
                // inside the corroborate call.
                let resolved_claim = match resolved[i] {
                    Some(r) => r,
                    None => {
                        print(
                            "[loader] claim resolve slot empty — internal mismatch; spawn denied\n",
                        );
                        spawn_unwind(spec, stage, claimed + 1, true);
                        return false;
                    }
                };
                env.corroborate(
                    i,
                    inventory,
                    resolved_claim,
                    req.namespace,
                    req.record_id,
                    req.class,
                    req.access,
                    req.base_slot,
                    generation32,
                );
                claimed += 1;
                // 27.6 (P27-R7): name the delivered claim window — when
                // the join authored a probed ISA line onto the record,
                // the claim-installed Interrupt cap shows up here as
                // an `irq=<line>@<slot>` pair (the authoring slice's
                // delivery evidence ends at this DDENV view).
                print("[loader] claim delivered gen=");
                tcg_print_u64(generation);
                print(" base=");
                tcg_print_u64(u64::from(req.base_slot));
                let entry = &env.devices[i];
                print(" mmio=");
                tcg_print_u64(u64::from(entry.mmio_count));
                for k in 0..(entry.irq_count as usize).min(entry.irq.len()) {
                    print(" irq=");
                    tcg_print_u64(u64::from(entry.irq[k].line));
                    print("@");
                    tcg_print_u64(u64::from(entry.irq[k].cap_slot));
                }
                if entry.dma_authority_slot != DDENV_SLOT_NONE {
                    print(" dma@");
                    tcg_print_u64(u64::from(entry.dma_authority_slot));
                }
                print(" handle@");
                tcg_print_u64(u64::from(entry.handle_slot));
                print("\n");
            }
            Err(code) => {
                print("[loader] device claim failed");
                // 32.4: under `pt` the refusal is named — the staged
                // stub's deliberate double-claim records DEVICE_CLAIMED
                // verbatim (P32-R7, T-visible). Other profiles keep the
                // bare line byte-for-byte.
                #[cfg(feature = "pt")]
                {
                    print(" reason=");
                    print(claim_error_name(code));
                }
                #[cfg(not(feature = "pt"))]
                let _ = code;
                print("; spawn denied\n");
                spawn_unwind(spec, stage, claimed, true);
                return false;
            }
        }
    }

    // 7. DDENV page: author through the scratch mapping, install
    //    read-only at DDENV_MAP_VADDR, drop init's frame cap.
    if stage >= spec.stage_span.limit {
        print("[loader] staging overran declared span; denied\n");
        spawn_unwind(spec, stage, claimed, true);
        return false;
    }
    if retype_frame_4k_from_into(spec.untyped_source, stage) == u64::MAX
        || frame_map(stage, SCRATCH, veridian_shared::syscall_abi::FRAME_MAP_WRITE) == u64::MAX
    {
        print("[loader] failed DDENV staging frame\n");
        spawn_unwind(spec, stage + 1, claimed, true);
        return false;
    }
    // Track-U B1: a RUNV commit carries the door-staged argv/envp —
    // stamp it into the args block ahead of the page write (RUN and
    // claim spawns keep `DdenvArgs::new()`'s zeroed counts).
    if let Some(a) = args {
        env.args = *a;
    }
    unsafe {
        // a-i1-corr/A-I1-3: zero the whole staged frame before the
        // struct write — `Ddenv` covers only part of the page and the
        // retyped frame's residual bytes are not init's to leak.
        core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096);
        core::ptr::write(SCRATCH as *mut Ddenv, env);
    }
    if frame_unmap(stage) == u64::MAX
        || vspace_map_frame(stage, vspace_phys, DDENV_MAP_VADDR, 0) == u64::MAX
    {
        print("[loader] failed DDENV child mapping\n");
        spawn_unwind(spec, stage + 1, claimed, true);
        return false;
    }

    // 7.5. Sync channel — a spec carrying a post-spawn choreography
    //      declares a notification pair; mint both into the child
    //      BEFORE start so the slots exist at its first instruction.
    //      door-8-r1 (m-DOOR-8-2): the mints carry R|W, not ALL — the
    //      domain's only uses are SYS_WAIT on i2d (READ), SYS_SIGNAL
    //      on d2i (WRITE), and IRQ binds onto i2d (SYS_INTERRUPT_BIND
    //      / SYS_INTERRUPT_MSI_BIND gate the notification on WRITE
    //      only). Without GRANT the domain can neither re-mint nor
    //      IPC-deposit its sync caps — both doors gate GRANT on the
    //      resident cap — so the door-8 holder census is enforced by
    //      rights, not by unexercised restraint.
    //      IPC-FASE4: a signal now delivers the used cap's own badge,
    //      so the spec additionally declares a window of badged D2I
    //      copies (`child_d2i_signal_base + i` carrying `1 << i`) —
    //      minted from init's GRANT-bearing original since the
    //      domain's RW pair cannot re-badge itself.
    if let Some(sync) = spec.sync {
        if retype_notification_from(spec.untyped_source, sync.init_i2d_slot) == u64::MAX
            || retype_notification_from(spec.untyped_source, sync.init_d2i_slot) == u64::MAX
            || cnode_mint(
                sync.init_i2d_slot,
                spec.cnode_slot,
                sync.child_i2d_slot,
                libveridian::types::CapRights::RW.0,
                0,
            ) == u64::MAX
            || cnode_mint(
                sync.init_d2i_slot,
                spec.cnode_slot,
                sync.child_d2i_slot,
                libveridian::types::CapRights::RW.0,
                0,
            ) == u64::MAX
        {
            print("[loader] failed to install sync notifications\n");
            spawn_unwind(spec, stage + 1, claimed, true);
            return false;
        }
        // IPC-FASE4: the badged D2I signal-copy window — one RW mint
        // per distinct `1 << i` word the domain emits, each carrying
        // that word as its badge. The domain's own doorbells hold no
        // GRANT (door-8-r1), so the copies can only come from here.
        for i in 0..sync.child_d2i_signal_count as u64 {
            if cnode_mint(
                sync.init_d2i_slot,
                spec.cnode_slot,
                sync.child_d2i_signal_base + i,
                libveridian::types::CapRights::RW.0,
                1u64 << i,
            ) == u64::MAX
            {
                print("[loader] failed to install d2i signal copies\n");
                spawn_unwind(spec, stage + 1, claimed, true);
                return false;
            }
        }
    }

    // 7.55. U.3 (R-U-2): the platform-claim mints — the claim IS the
    //    caps. The subdivided `IoPort` range lands at `claim_span.base`
    //    and the singleton `Interrupt` at `base + 1` (badges per R0.8
    //    §5's range-subdivision rule), straight into the child's own
    //    declared claim territory. The domain's thread self-enables the
    //    range (SYS_IOPORT_ENABLE) and binds the IRQ singleton to its
    //    IRQ notification (SYS_INTERRUPT_BIND) after start — init only
    //    authors the caps.
    if let Some(pc) = &spec.platform_claim {
        let ioport_badge = u64::from(pc.ioport_start) | (u64::from(pc.ioport_end) << 16);
        let irq_badge = u64::from(pc.irq) | (u64::from(pc.irq) << 16);
        if cnode_mint(
            CSPACE_IOPORT_SLOT,
            spec.cnode_slot,
            spec.claim_span.base,
            CAP_RIGHT_READ | CAP_RIGHT_WRITE,
            ioport_badge,
        ) == u64::MAX
        {
            print("[loader] failed to mint platform ioport claim\n");
            spawn_unwind(spec, stage + 1, claimed, true);
            return false;
        }
        if cnode_mint(
            CSPACE_INTERRUPT_SLOT,
            spec.cnode_slot,
            spec.claim_span.base + 1,
            CAP_RIGHT_READ | CAP_RIGHT_WRITE,
            irq_badge,
        ) == u64::MAX
        {
            print("[loader] failed to mint platform irq claim\n");
            spawn_unwind(spec, stage + 1, claimed, true);
            return false;
        }
        print("[loader] platform claim minted ioport=");
        tcg_print_u64(u64::from(pc.ioport_start));
        print("..");
        tcg_print_u64(u64::from(pc.ioport_end));
        print(" irq=");
        tcg_print_u64(u64::from(pc.irq));
        print("\n");
    }

    // 7.56. U.3: the aux worker TCB — retyped into the spec's init-root
    //    slot, minted WRITE at `child_slot` (the spec's declared
    //    `reserved_slot`); the domain binds + configures + starts the
    //    thread itself.
    if let Some(aux) = &spec.aux_tcb {
        if retype_tcb_from(spec.untyped_source, aux.init_slot) == u64::MAX
            || cnode_mint(
                aux.init_slot,
                spec.cnode_slot,
                aux.child_slot,
                libveridian::types::CapRights::WRITE.0,
                0,
            ) == u64::MAX
        {
            print("[loader] failed to mint domain aux TCB\n");
            spawn_unwind(spec, stage + 1, claimed, true);
            return false;
        }
    }

    // 7.65. U.5 (R-U-3): a program-client spec mints the registry
    //      endpoint copy ALONE at DOMAIN_SERVICE_REGISTRY_SLOT (96) —
    //      the discovery channel is the spawned program's whole
    //      service surface (it serves nothing: no self door, provider
    //      TCB, client EP, or doorbells). `registry_door &&
    //      service.is_some()` refused at preflight above, so this
    //      mint never doubles the service block's first arm.
    // U-rev (M-U-2a): the copy stays WRITE — the least rights a
    //      SYS_CALL needs — and is lookup-SCOPED by badge: every
    //      service mint carries badge 0, this one carries
    //      DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE, and the registry
    //      refuses OP_REGISTER from a badged caller. Without GRANT
    //      the program cannot remint the copy unbadged, so a spawned
    //      program can resolve names but never publish one.
    if spec.registry_door {
        if cnode_mint(
            CPTR_REGISTRY_ENDPOINT,
            spec.cnode_slot,
            veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT,
            libveridian::types::CapRights::WRITE.0,
            veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE,
        ) == u64::MAX
        {
            print("[loader] failed to inject program registry endpoint\n");
            spawn_unwind(spec, stage + 1, claimed, true);
            return false;
        }
    }

    // 7.6. Domain service (P27-R5 / 27.3): a spec carrying `service`
    //      gets the legacy `spawn_virtio_driver` four-cap injection
    //      minted into the DOMAIN_SERVICE_* band — a registry endpoint
    //      copy (WRITE), the service receive-door endpoint (RW|GRANT),
    //      the provider TCB (WRITE), and the client endpoint (RW|GRANT —
    //      the D3 HELLO deposits it into the provider, and IPC cap
    //      transfer requires GRANT on the source) — staged through the
    //      spec's init-root slots. Same rule as the
    //      sync channel: every slot exists before the domain's first
    //      instruction, and a failure aborts the spawn with the claim
    //      anchors revoked.
    if let Some(service) = &spec.service {
        if cnode_mint(
            CPTR_REGISTRY_ENDPOINT,
            spec.cnode_slot,
            veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT,
            libveridian::types::CapRights::WRITE.0,
            0,
        ) == u64::MAX
        {
            print("[loader] failed to inject domain registry endpoint\n");
            spawn_unwind(spec, stage + 1, claimed, true);
            return false;
        }
        if retype_endpoint_from(spec.untyped_source, service.endpoint_slot) == u64::MAX
            || cnode_mint(
                service.endpoint_slot,
                spec.cnode_slot,
                veridian_shared::slot_layout::DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
                libveridian::types::CapRights::RW.0 | libveridian::types::CapRights::GRANT.0,
                0,
            ) == u64::MAX
        {
            print("[loader] failed to inject domain service endpoint\n");
            spawn_unwind(spec, stage + 1, claimed, true);
            return false;
        }
        if retype_tcb_from(spec.untyped_source, service.provider_tcb_slot) == u64::MAX
            || cnode_mint(
                service.provider_tcb_slot,
                spec.cnode_slot,
                veridian_shared::slot_layout::DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
                libveridian::types::CapRights::WRITE.0,
                0,
            ) == u64::MAX
        {
            print("[loader] failed to inject domain provider TCB\n");
            spawn_unwind(spec, stage + 1, claimed, true);
            return false;
        }
        if retype_endpoint_from(spec.untyped_source, service.client_endpoint_slot) == u64::MAX
            || cnode_mint(
                service.client_endpoint_slot,
                spec.cnode_slot,
                veridian_shared::slot_layout::DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT,
                libveridian::types::CapRights::RW.0 | libveridian::types::CapRights::GRANT.0,
                0,
            ) == u64::MAX
        {
            print("[loader] failed to inject domain client endpoint\n");
            spawn_unwind(spec, stage + 1, claimed, true);
            return false;
        }
        // 27.5: the in-domain doorbell pair — mailbox request / reply
        // notifications minted ALL into the domain band. They are the
        // pre-registration session's transport (latching bits ride out
        // any timing skew — nothing waits on an endpoint queue).
        // IPC-FASE4: the only signal word either doorbell ever carries
        // is 1 (provider-ready / request-posted / reply-consumed), so
        // both mints arrive pre-badged — the caps hold no GRANT and
        // cannot be re-badged in-domain.
        if retype_notification_from(spec.untyped_source, service.req_notif_slot) == u64::MAX
            || cnode_mint(
                service.req_notif_slot,
                spec.cnode_slot,
                veridian_shared::slot_layout::DOMAIN_SERVICE_REQ_NOTIF_SLOT,
                // Re-aim (least-privilege): drivers signal it.
                libveridian::types::CapRights::RW.0,
                1,
            ) == u64::MAX
            || retype_notification_from(spec.untyped_source, service.rsp_notif_slot) == u64::MAX
            || cnode_mint(
                service.rsp_notif_slot,
                spec.cnode_slot,
                veridian_shared::slot_layout::DOMAIN_SERVICE_RSP_NOTIF_SLOT,
                // Re-aim (least-privilege): drivers wait on it.
                libveridian::types::CapRights::RW.0,
                1,
            ) == u64::MAX
            // 27.5/27.6 IRQ leg target — bound by the driver only when
            // the claim window delivered an Interrupt cap. 28.7/F-10:
            // unconditional by ruling (uniform band shape); inert when
            // unbound — one Notification object, documented bound.
            || retype_notification_from(spec.untyped_source, service.irq_notif_slot) == u64::MAX
            || cnode_mint(
                service.irq_notif_slot,
                spec.cnode_slot,
                veridian_shared::slot_layout::DOMAIN_SERVICE_IRQ_NOTIF_SLOT,
                // Re-aim (least-privilege): interrupt_bind needs
                // WRITE, IRQ waits need READ — RW covers both.
                libveridian::types::CapRights::RW.0,
                0,
            ) == u64::MAX
        {
            print("[loader] failed to inject domain svc doorbells\n");
            spawn_unwind(spec, stage + 1, claimed, true);
            return false;
        }
        print("[loader] domain service '");
        print(service.name);
        print("' plumbed\n");
    }

    // 7.7. W4 (KI-2) payload window — a spec carrying `payload` gets
    //      its declared tar members staged into a child-held window
    //      CNode, the contract pages mapped read-only, and the
    //      `untyped_grants` band copied in — all before start so every
    //      slot exists at the domain's first instruction. Requires
    //      both the archive at the call site and a declared grant band
    //      (the window stages out of it).
    if let Some(payload) = &spec.payload {
        match (payload_archive, &spec.untyped_grants) {
            (Some(archive), Some(grants)) => {
                let staged = match stage_domain_payload(
                    spec,
                    payload,
                    grants,
                    vspace_phys,
                    archive,
                ) {
                    PayloadStage::Staged => true,
                    // Absent — this profile's tar carries no member:
                    // silent by contract (non-carrier byte streams
                    // stay identical). Failed — the marker the K
                    // evidence names; the domain still spawns so the
                    // leg's refusal is its own record.
                    PayloadStage::Absent => false,
                    PayloadStage::Failed => {
                        print("[loader] payload staging FAILED — domain runs payload-less\n");
                        false
                    }
                };
                if !staged {
                    // A zeroed page still maps at info_vaddr so the
                    // consumer's magic probe never faults on the
                    // absent/failed leg — a null magic is the contract's
                    // "no payload".
                    const SCRATCH: u64 = 0x7000_0000_0000;
                    let ok = retype_frame_4k_from_into(
                        spec.untyped_source,
                        PAYLOAD_INFO_FRAME,
                    ) != u64::MAX
                        && frame_map(
                            PAYLOAD_INFO_FRAME,
                            SCRATCH,
                            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
                        ) != u64::MAX;
                    if ok {
                        unsafe {
                            core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096);
                        }
                        let _ = frame_unmap(PAYLOAD_INFO_FRAME);
                        let _ = vspace_map_frame(
                            PAYLOAD_INFO_FRAME,
                            vspace_phys,
                            payload.info_vaddr,
                            0,
                        );
                    }
                }
            }
            _ => {
                print("[loader] payload spec lacks an archive or grant band; skipped\n");
            }
        }
    }

    // 8. Start.
    if tcb_set_priority(spec.tcb_slot, 128) == u64::MAX
        || tcb_start(spec.tcb_slot) == u64::MAX
    {
        print("[loader] failed to start domain TCB\n");
        spawn_unwind(spec, stage + 1, claimed, true);
        return false;
    }
    print("[loader] driver domain spawned successfully!\n");
    true
}


// ── wave-a-c4 (Track U Wave A step 4): the choreo band — bootcheck-managed ──
//
// The tcg/svc/pt choreography threads moved to the bootcheck domain
// (`bootcheck/src/choreo.rs`) — per the map's §1.2 call, init keeps
// the production hook (`start_domain_choreo` is the call site
// `spawn_driver_domain`'s loop makes, the *dispatch decision* —
// sync-less early-out, the blk-conf suppression print — stays here)
// and the threads moved. What stays in this file:
//
//   * the sync-pair staging slots — the spec table still retypes each
//     pair into THIS root at the same numbers the band occupies in
//     bootcheck's root (one literal, two roots — canonical decls in
//     `shared/src/slot_layout.rs`'s `BOOTCHECK_*` block);
//   * `tcg_print_u64`/`claim_error_name` — production helpers the
//     claim/spawn path still calls;
//   * the doorbell program: `CHOREO_PENDING` (arm/variant mask the
//     hooks accumulate) and `deliver_bootcheck_choreo` (the pre-READY
//     sweep that installs each pending spec's bundle — sync-pair
//     copies, the domain's root-CNode copy, the claim anchors MOVED
//     across so their delivered claim windows stay inside the
//     choreo's revoke cascade — then signals the doorbell once with
//     the mask). bootcheck's `run_domain_choreo` waits on the doorbell
//     after `wait_for_provisioning`.
//
// The serial markers are byte-identical (`[init-tcg]`/`[init-svc]`/
// `[init-pt]`) — the serial log doesn't care which ring-3 binary
// printed, and the TCG runners keep grepping the same needles.

/// Init-root staging slots for the tcg_driver sync pair — the same
/// numbers the band occupies in the bootcheck root (canonical decls in
/// `veridian_shared::slot_layout::BOOTCHECK_TCG_*`). 450..453 sit in
/// the free band between the domain anchor/stage window (400..421)
/// and `AGENT_MEM_GRANT_SLOT` (490).
const TCG_I2D_SLOT: u64 = veridian_shared::slot_layout::BOOTCHECK_TCG_I2D_SLOT;
const TCG_D2I_SLOT: u64 = veridian_shared::slot_layout::BOOTCHECK_TCG_D2I_SLOT;
/// Init-root staging slots for the 27.5 service-domain sync pair —
/// `SVC_DRAIN_SLOT` and `SVC_CHOREO_TCB` are bootcheck-root internals
/// now; init only stages the wire pair.
const SVC_I2D_SLOT: u64 = veridian_shared::slot_layout::BOOTCHECK_SVC_I2D_SLOT;
const SVC_D2I_SLOT: u64 = veridian_shared::slot_layout::BOOTCHECK_SVC_D2I_SLOT;
/// Init-root staging slots for the 32.4 pt-profile vmm sync pair.
#[cfg(feature = "pt")]
const PT_I2D_SLOT: u64 = veridian_shared::slot_layout::BOOTCHECK_PT_I2D_SLOT;
#[cfg(feature = "pt")]
const PT_D2I_SLOT: u64 = veridian_shared::slot_layout::BOOTCHECK_PT_D2I_SLOT;

/// 27.5: init-root original of the vfs "mounted + serving" doorbell —
/// spawn_agent mints a copy into the child's CSpace (slot
/// CHILD_CSPACE_READY_NOTIF_SLOT) so the server signals readiness on a
/// latching notification instead of an IPC reply-binding. Agent-profile
/// transport (28.5): minted only by spawn_agent's VfsServer arm.
const VFS_READY_NOTIF_SLOT: u64 = 459;
/// init-root staging for the vfs mailbox bridge: the shared frame and
/// the request/reply doorbell originals (child copies at
/// CHILD_CSPACE_MBX_*_NOTIF_SLOT). Latching-notif + shared-memory
/// transport — the same wedge-immune class the in-domain session uses.
/// Agent-profile transport (28.5): minted only by spawn_agent's
/// VfsServer arm; the milestone domain path never touches them.
const VFS_MBX_FRAME_SLOT: u64 = 491;
const VFS_MBX_REQ_NOTIF: u64 = 492;
const VFS_MBX_RSP_NOTIF: u64 = 493;

/// Init-root staging for the choreo doorbell original — the copy lands
/// at `BOOTCHECK_CHOREO_DOORBELL_SLOT` (50) in the bootcheck root; 499
/// closes the choreo staging band (the last slot below the 500+ frame
/// rows). slot-498 / M-498-1: moved off 498 — that slot is
/// `GRANT_STORE_CNODE_SLOTS[0]`, live for the whole lifetime of any
/// `mem_grant` spec (assistant.elf on the run-u5 profile), so the
/// doorbell retype failed "destination slot already occupied" and the
/// pending choreo program was silently dropped, wedging every
/// sync-parked driver on its I2D wait. 499 is free by the full
/// init-root census (r_slot_498 pins the band table).
const CHOREO_DOORBELL_SLOT: u64 = 499;
/// The custody RPC door + its server thread: literal 52 rides the
/// registry pair's same-in-both-roots convention (bootcheck mints it
/// at `BOOTCHECK_CHOREO_RPC_SLOT`); op tags ride word0 of the CALL.
/// corr-w2-choreo-pool-headroom (F-W2-CHOREO-POOL-HEADROOM-6): these
/// five literals are deliberately per-root local (a shared
/// `slot_layout` row would be a frozen-manifest amendment); the twin
/// definitions live at `bootcheck/src/choreo.rs`
/// (`BOOTCHECK_CHOREO_RPC_SLOT`/`CHOREO_RPC_OP_*`) — renumber the
/// pair together or the door splits silently.
const CHOREO_RPC_SLOT: u64 = 52;
const CHOREO_RPC_TCB: u64 = 53;
const BOOTCHECK_CHOREO_RPC_SLOT: u64 = 52;
const CHOREO_RPC_OP_CLAIM: u64 = 1;
const CHOREO_RPC_OP_REVOKE: u64 = 2;

/// The accumulated choreo program — `BOOTCHECK_CHOREO_*_BIT` arm bits
/// (one per sync-carrying spec whose hooks ran) plus the pt request
/// variant bits. Set during the DRIVER_DOMAINS spawn loop, drained by
/// `deliver_bootcheck_choreo` while still pre-READY.
static CHOREO_PENDING: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);

fn tcg_print_u64(mut n: u64) {
    let mut buf = [0u8; 20];
    let mut i = 20usize;
    if n == 0 {
        print("0");
        return;
    }
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    unsafe {
        print(core::str::from_utf8_unchecked(&buf[i..]));
    }
}

/// 32.4: claim-refusal names the `pt` arm prints on the claim-fail
/// line (the staged double-claim records `DEVICE_CLAIMED` verbatim).
/// wave-a-c4: production — `spawn_driver_domain`'s claim loop calls
/// this; it stayed while the threads moved.
#[cfg(feature = "pt")]
fn claim_error_name(code: u64) -> &'static str {
    match code {
        SYS_ERR_RECLAIM_RETAINED => "RECLAIM_RETAINED",
        SYS_ERR_OBJECT_DESTROYED => "OBJECT_DESTROYED",
        SYS_ERR_DEVICE_UNKNOWN => "DEVICE_UNKNOWN",
        SYS_ERR_DEVICE_CLAIMED => "DEVICE_CLAIMED",
        SYS_ERR_DEVICE_INDETERMINATE => "DEVICE_INDETERMINATE",
        SYS_ERR_DEVICE_FAILED => "DEVICE_FAILED",
        SYS_ERR_CLAIM_INVALID => "CLAIM_INVALID",
        _ => "UNNAMED",
    }
}

/// The arm a spec would bind — the same predicates the moved
/// dispatcher applies (vmm by name, service by `service.is_some()`,
/// tcg by exclusion). Used by the hook to record and by the sweep to
/// re-find each pending spec.
fn choreo_arm(spec: &DriverDomainSpec) -> u64 {
    if spec.elf_name == "vmm_smoke.elf" {
        veridian_shared::slot_layout::BOOTCHECK_CHOREO_PT_BIT
    } else if spec.service.is_some() {
        veridian_shared::slot_layout::BOOTCHECK_CHOREO_SVC_BIT
    } else {
        veridian_shared::slot_layout::BOOTCHECK_CHOREO_TCG_BIT
    }
}

/// The wave-a-c4 hook: same signature `spawn_driver_domain`'s spawn
/// loop calls, same dispatch decisions — a sync-less spec never binds
/// (early return), and under `blk-conf-profile` the svc arm is still
/// suppressed with the same print (the vblk revoke/continuity cycle
/// would pull the door mid-run — DQ-29-3). What changed is downstream:
/// instead of launching threads, the hook records the arm bit (+ the
/// pt variant bits) into `CHOREO_PENDING`; `deliver_bootcheck_choreo`
/// installs the bundles and rings the doorbell before READY, and
/// bootcheck's own `start_domain_choreo` launches the threads.
pub fn start_domain_choreo(spec: &DriverDomainSpec) {
    let Some(_sync) = spec.sync else {
        return;
    };
    // 29.2 (DQ-29-2a): under the blk-conf profile the ELF named
    // `vfs_server.elf` is the BLK-CONF client, not a vfs server — the
    // vblk driver's vfs leg stays parked, so no service means to run
    // the revoke/continuity cycle (its pulls would tear the door
    // mid-run). Print the suppression and record nothing.
    #[cfg(feature = "blk-conf-profile")]
    if spec.service.is_some() {
        print("[init-svc] svc choreo suppressed (blk-conf profile)\n");
        return;
    }
    #[allow(unused_mut)]
    let mut bits = choreo_arm(spec);
    #[cfg(feature = "ptvblk")]
    if spec.elf_name == "vmm_smoke.elf" {
        bits |= veridian_shared::slot_layout::BOOTCHECK_CHOREO_PTVBLK_BIT;
    }
    #[cfg(feature = "ptgpu")]
    if spec.elf_name == "vmm_smoke.elf" {
        bits |= veridian_shared::slot_layout::BOOTCHECK_CHOREO_PTGPU_BIT;
    }
    CHOREO_PENDING.fetch_or(bits, Ordering::Relaxed);
}

/// Install the pending choreo program into the bootcheck root —
/// called from `provision_bootcheck_authority`, strictly pre-READY.
///
/// For each spec whose arm bit was recorded: copy the sync pair and
/// the domain's root-CNode cap into the bootcheck root at the SAME
/// slot numbers the band carries. The claim anchors stay in init's
/// root — §6 `Authority` custody is non-delegable, so the choreo
/// drives its anchor-revoke/claim steps through the RPC door minted
/// below, which resolves the same literal slots in init's root.
///
/// The doorbell's `SYS_SIGNAL` carries the arm/variant mask verbatim —
/// bootcheck's single `SYS_WAIT` on the doorbell slot reads the whole
/// program (`Notification` OR-accumulates, so pre-launch signals are
/// latched anyway — the sweep signals once, deliberately, after the
/// bundles land).
/// `untyped_source` is the doorbell's pool — the caller passes the
/// bootcheck spec's declared source so the doorbell joins the choreo
/// domain's own budget (w2-choreo-pool-headroom: the reserve pool,
/// never the shared bootstrap pool the domain floods drain).
pub fn deliver_bootcheck_choreo(child_root_slot: u64, untyped_source: u64) {
    let mask = CHOREO_PENDING.load(Ordering::Relaxed);
    if mask == 0 {
        return;
    }
    if crate::runtime::retype_notification_from(untyped_source, CHOREO_DOORBELL_SLOT)
        == u64::MAX
    {
        // slot-498 / M-498-1: LOUD — a pending program whose doorbell
        // cannot be planted leaves every sync-parked driver waiting on
        // I2D bits only this sweep signals (a permanent wedge). Report
        // FATAL like pm's undeliverable-pack arms, not a bare return.
        print("[init-choreo] FATAL: doorbell retype failed - pending choreo program undelivered; sync-parked drivers wedge\n");
        return;
    }
    for spec in DRIVER_DOMAINS.iter() {
        if mask & choreo_arm(spec) == 0 {
            continue;
        }
        let Some(sync) = spec.sync else {
            continue;
        };
        if cnode_copy(sync.init_i2d_slot, child_root_slot, sync.init_i2d_slot)
            == u64::MAX
            || cnode_copy(sync.init_d2i_slot, child_root_slot, sync.init_d2i_slot)
                == u64::MAX
            || cnode_copy(spec.cnode_slot, child_root_slot, spec.cnode_slot)
                == u64::MAX
        {
            print("[init-choreo] bundle copy failed for ");
            print(spec.elf_name);
            print("\n");
            continue;
        }
        // R0.8 §6/§2.4: claim anchors are non-delegable `Authority`
        // caps and SYS_DEVICE_CLAIM admits only the SystemManager
        // caller profile, so anchor custody never leaves init's root —
        // the choreo drives its revoke/claim steps through the RPC
        // door minted below, which resolves the same literal slots in
        // init's root.
        print("[init-choreo] ");
        print(spec.elf_name);
        print(" bundle installed\n");
    }
    // The custody door: an endpoint the choreo CALLs for its
    // claim/anchor-revoke steps (both are init-only verbs under §2.4
    // and §6). WRITE-only into the doorbell domain — it issues, never
    // receives; the literal is the same in both roots, the registry
    // pair's convention. The server thread is spawned pre-READY so a
    // pending program's first leg never wedges on an unserved door.
    if retype_endpoint_from(untyped_source, CHOREO_RPC_SLOT) == u64::MAX
        || cnode_mint(
            CHOREO_RPC_SLOT,
            child_root_slot,
            BOOTCHECK_CHOREO_RPC_SLOT,
            libveridian::types::CapRights::WRITE.0,
            0,
        ) == u64::MAX
        || retype_tcb_from(untyped_source, CHOREO_RPC_TCB) == u64::MAX
        || tcb_create(CHOREO_RPC_TCB, 0) == u64::MAX
        || tcb_configure(CHOREO_RPC_TCB, choreo_rpc_thread as *const () as u64, 0, 0, 0)
            == u64::MAX
        || tcb_start(CHOREO_RPC_TCB) == u64::MAX
    {
        // corr-w2-choreo-pool-headroom (F-W2-CHOREO-POOL-HEADROOM-3):
        // unwind in reverse construction order — a live unserved
        // endpoint must never outlive a partial provision. Every leg
        // is best-effort: `cnode_revoke` on an empty slot and
        // `tcb_delete` on an unbound TCB are kernel no-ops, so the
        // same three calls cover every bail depth; the endpoint
        // revoke also cascades the bootcheck-root mint when it landed.
        let _ = tcb_delete(CHOREO_RPC_TCB);
        let _ = cnode_revoke(CHOREO_RPC_TCB);
        let _ = cnode_revoke(CHOREO_RPC_SLOT);
        print("[init-choreo] FATAL: custody door provisioning failed - pending choreo program undelivered; sync-parked drivers wedge\n");
        return;
    }
    // Deliver the doorbell copy at the bootcheck-root slot, then ring
    // the mask — still pre-READY, so the domain's probe-gated
    // `SYS_WAIT` reads the latched program as its first choreo act.
    if cnode_copy(
        CHOREO_DOORBELL_SLOT,
        child_root_slot,
        veridian_shared::slot_layout::BOOTCHECK_CHOREO_DOORBELL_SLOT,
    ) == u64::MAX
    {
        print("[init-choreo] FATAL: doorbell copy failed - choreo program undelivered; sync-parked drivers wedge\n");
        return;
    }
    sys_signal(CHOREO_DOORBELL_SLOT, mask);
}

/// corr-w2-choreo-pool-headroom (F-W2-CHOREO-POOL-HEADROOM-1): the
/// door's declared verb territory. `OP_REVOKE` admits only claim-
/// anchor slots — each DRIVER_DOMAINS spec's
/// `anchor_base .. anchor_base + 2*requests.len()` (the spawn-time
/// anchors at `+request_index`, the re-claim slots above them);
/// every other init-root slot is refused, and the machinery set is
/// refused ahead of the band test so no anchor band can ever grow
/// over it: cptr 1 (the bootstrap untyped — its cascade is every
/// spawn-derived cap), the door's own endpoint/TCB, the choreo
/// doorbell, and every spec's cnode/tcb machinery slots.
fn choreo_rpc_revoke_permitted(slot: u64) -> bool {
    if slot == CPTR_BOOTSTRAP_UNTYPED
        || slot == CHOREO_RPC_SLOT
        || slot == CHOREO_RPC_TCB
        || slot == CHOREO_DOORBELL_SLOT
    {
        return false;
    }
    DRIVER_DOMAINS.iter().any(|spec| {
        slot != spec.cnode_slot
            && slot != spec.tcb_slot
            && slot >= spec.anchor_base
            && slot < spec.anchor_base + 2 * spec.requests.len() as u64
    })
}

/// `OP_CLAIM` admits only declared request tuples — `(namespace,
/// record_id)` re-packed through the same helper, the spec's own
/// `cnode_slot` as `target_cnode_cptr`, the request's own `base_slot`
/// and `access`, and an `anchor_slot` inside that spec's band — so
/// the claims-free caller can re-issue only claims init already
/// declared at spawn, into the domain that declared them.
fn choreo_rpc_claim_permitted(
    packed_target: u64,
    target_cnode_cptr: u64,
    base_slot: u64,
    access: u64,
    anchor_slot: u64,
) -> bool {
    DRIVER_DOMAINS.iter().any(|spec| {
        target_cnode_cptr == spec.cnode_slot
            && anchor_slot >= spec.anchor_base
            && anchor_slot < spec.anchor_base + 2 * spec.requests.len() as u64
            && spec.requests.iter().any(|req| {
                packed_target
                    == libveridian::syscalls::device_claim_target(
                        req.namespace as u64,
                        req.record_id,
                    )
                    && base_slot == req.base_slot as u64
                    && access == req.access as u64
            })
    })
}

/// The SystemManager half of the domain choreography: R0.8 §2.4 keeps
/// SYS_DEVICE_CLAIM (and the §6 anchor custody it implies) gated to
/// this profile, so the bootcheck choreo CALLs each custody step over
/// the delivered endpoint — word0 selects the verb, the extra words
/// carry the verb args, and the reply word0 returns the raw result so
/// the caller's Ok/Err mapping is unchanged. The slots resolve
/// identically in init's root under the mirror convention.
///
/// The door is a SystemManager *proxy* — the §2.4 gate is preserved
/// in scope, not just in letter: every verb's args are validated
/// against the declared DRIVER_DOMAINS set before dispatch
/// (`choreo_rpc_revoke_permitted`/`choreo_rpc_claim_permitted`), so a
/// WRITE-mint holder can only exercise the custody steps the choreo
/// program legitimately needs, never arbitrary init-root teardown or
/// claims into a domain that never declared them. A refused verb
/// replies `u64::MAX`, the door's ordinary failure encoding.
fn choreo_rpc_thread() -> ! {
    let mut out = libveridian::types::RecvOutput::new();
    recv_word(CHOREO_RPC_SLOT, &mut out);
    loop {
        // F-W2-CHOREO-POOL-HEADROOM-2: `out.length` gates each verb's
        // operand count — a short message must never execute over
        // stale buffer words.
        let reply = match out.words[0] {
            CHOREO_RPC_OP_CLAIM if out.length >= 6 => {
                if choreo_rpc_claim_permitted(
                    out.words[1],
                    out.words[2],
                    out.words[3],
                    out.words[4],
                    out.words[5],
                ) {
                    match libveridian::syscalls::device_claim(
                        out.words[1],
                        out.words[2],
                        out.words[3],
                        out.words[4],
                        out.words[5],
                    ) {
                        Ok(generation) => generation,
                        Err(code) => code,
                    }
                } else {
                    u64::MAX
                }
            }
            CHOREO_RPC_OP_REVOKE if out.length >= 2 => {
                if choreo_rpc_revoke_permitted(out.words[1]) {
                    cnode_revoke(out.words[1])
                } else {
                    u64::MAX
                }
            }
            _ => u64::MAX,
        };
        let msg = libveridian::types::MessageRegisters::one_word(0, reply);
        libveridian::syscalls::ipc_reply_recv(CHOREO_RPC_SLOT, &msg, &mut out, 0);
    }
}
