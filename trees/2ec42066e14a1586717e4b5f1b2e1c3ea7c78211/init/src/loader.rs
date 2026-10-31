use crate::elfplan;
use crate::runtime::*;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Exclusive upper bound for user-space virtual addresses the init
/// loader may map: one past `USER_CANONICAL_TOP`
/// (`kernel/src/mm/user_range.rs` — `0x0000_7FFF_FFFF_FFFF`), the bound
/// `SYS_VSPACE_MAP_FRAME` enforces per page and the kernel-side
/// `load_elf` derives from the same constant. Anything a `PT_LOAD`
/// claims above this is rejected here, before the first frame is
/// staged, rather than dying mid-spawn on the syscall's per-page check.
const USER_SPACE_LIMIT: u64 = 0x0000_8000_0000_0000;

/// Init's own-VSpace scratch window: a single 4 KiB page used to stage
/// each child frame before it is mapped into the child's VSpace.
const SCRATCH_VADDR: u64 = 0x7000_0000_0000;

/// Map every validated `PT_LOAD` segment of `image` into `vspace_phys`,
/// staging bytes through the scratch window. `frame_slot` is the running
/// root-CNode frame-cursor; it is advanced once per mapped page.
///
/// All bounds were validated by `elfplan::ElfImage::parse`, so the only
/// failure modes here are resource failures (retype/map syscalls).
fn map_elf_image(
    image: &elfplan::ElfImage<'_>,
    vspace_phys: u64,
    frame_slot: &mut u64,
) -> Result<(), &'static str> {
    for seg in image.load_segments() {
        let mut flags = 0;
        if seg.flags & elfplan::PF_X != 0 {
            flags |= veridian_shared::syscall_abi::FRAME_MAP_EXEC;
        } // X
        if seg.flags & elfplan::PF_W != 0 {
            flags |= veridian_shared::syscall_abi::FRAME_MAP_WRITE;
        } // W

        let mut page_vaddr = seg.start_page();
        for _ in 0..seg.page_count() {
            if retype_frame_4k_into(*frame_slot) == u64::MAX {
                return Err("failed to allocate ELF frame");
            }
            if frame_map(
                *frame_slot,
                SCRATCH_VADDR,
                veridian_shared::syscall_abi::FRAME_MAP_WRITE,
            ) == u64::MAX
            {
                return Err("failed to map ELF scratch frame");
            }

            // Zero page (handles BSS / NOLOAD tails), then copy the
            // file-backed range this page intersects. The range is
            // in-bounds of the ELF image by `ElfImage::parse` contract.
            unsafe {
                core::ptr::write_bytes(SCRATCH_VADDR as *mut u8, 0, 4096);
                if let Some((file_offset, copy_size, page_offset)) =
                    seg.file_range_for_page(page_vaddr)
                {
                    core::ptr::copy_nonoverlapping(
                        image.data().as_ptr().add(file_offset as usize),
                        (SCRATCH_VADDR + page_offset as u64) as *mut u8,
                        copy_size,
                    );
                }
            }

            if frame_unmap(*frame_slot) == u64::MAX {
                return Err("failed to unmap ELF scratch frame");
            }
            if vspace_map_frame(*frame_slot, vspace_phys, page_vaddr, flags) == u64::MAX {
                return Err("failed to map ELF frame into child vspace");
            }
            *frame_slot += 1;
            page_vaddr += elfplan::PAGE_SIZE;
        }
    }
    Ok(())
}

const AGENT_CNODE_SLOT: u64 = 200;
const AGENT_TCB_SLOT: u64 = 201;
const FRAME_ALLOC_START: u64 = 500;
/// ADR-0009 (10.6): the VFS server uses agent_idx 4 for its metadata
/// slots (240/241/340/341), but `FRAME_ALLOC_START + 4*1000 = 4500`
/// exceeds the 12-bit root CNode radix — its frame window therefore needs
/// a dedicated band (mirroring the virtio driver, whose
/// VIRTIO_DRIVER_FRAME_BASE likewise decouples frame windows from the
/// agent index).
///
/// Placement is constrained by every other root-CNode consumer: the
/// 3100+ band is the P8 init-image window and 3700+ the phase-5 VM-pager
/// init-image window — both are *transient*, but they run inside
/// `sender_loop` AFTER the agents spawn, so frames parked there at spawn
/// time would make their retype fail and halt init in the validation
/// gauntlet. The band between the agent endpoint/scratch window
/// (300+idx*10 / 301+idx*10, last consumer slot 341) and
/// `AGENT_MEM_GRANT_SLOT` (490) is the only free contiguous range that
/// collides with no current user: 342..489, 148 slots — comfortably more
/// than the release ELF + stack footprint.
const VFS_FRAME_BASE: u64 = 342;
const AGENT_MEM_GRANT_SLOT: u64 = 490;
const AGENT_MEM_SOURCE_PAGES: usize = 1024;
const AGENT_MEM_TOTAL_PAGES: usize =
    AGENT_MEM_SOURCE_PAGES * veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.len();
static AGENT_MEM_ALLOCATED_PAGES: AtomicUsize = AtomicUsize::new(0);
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

/// Dedicated resource slots for the vfs_server agent (ADR-0009 §10.6).
///
/// The generic `FRAME_ALLOC_START + agent_idx * 1000` window puts index 4
/// at slot 4500, which is out of range for the init root CNode (2^12
/// slots, last valid index 4095): every PT_LOAD frame retype failed with
/// "destination slot out of range" and `spawn_agent` returned before the
/// server thread was ever started — the same bound the virtio driver's
/// dedicated window already respects. The server instead uses cnode/tcb
/// slots 240/241 (index 4) and a dedicated frame window at 342..490,
/// which sits between the agent self-endpoint/scratch range (ends at
/// 341 = 301 + 4*10) and AGENT_MEM_GRANT_SLOT (490); ~148 slots against
/// a ~50-frame ELF+stack footprint.
pub(crate) const VFS_SERVER_AGENT_IDX: u64 = 4;
const VFS_SERVER_FRAME_BASE: u64 = 342;

/// Holding CNodes ("grant tanks") for provisioned agent-memory frame caps
/// (root slots 491/492 — the free window between AGENT_MEM_GRANT_SLOT and
/// the first agent frame window at 500).
///
/// Phase-19 (R-19-3/REV-02) changed `SYS_CNODE_REVOKE` semantics: revoke
/// now sweeps the cap and reclaims the object with unmap-then-free, so the
/// provision loop's per-page revoke tore down each child mapping it had
/// just installed — every non-registry agent then hit #PF on its first
/// heap touch (no fault handler -> kernel halt). The grant model survives
/// by MOVING each frame cap into a holding tank instead: the grant slot
/// recycles, a live cap keeps the frame object (and the child's PTE)
/// alive, and the child still holds mapped memory, not caps.
/// Two 12-bit tanks (8192 slots) cover the whole pool (5 x 4 MiB sources
/// = 5120 pages max demand). Residual bound: each banked cap holds a CDT
/// node. MAX_CDT_NODES is now 12288 (parity with the frame registry), so
/// the default-profile demand — 16 MiB LLM heap (4096 pages) + 2 MiB
/// vision heap + LLM worker stacks ≈ 4.6k live edges — fits, and the
/// 8192-slot tank capacity (32 MiB of banked pages) is the next
/// provisioning ceiling, not the CDT.
const AGENT_MEM_TANK_SLOTS: [u64; 2] = [491, 492];
const AGENT_MEM_TANK_CAPACITY: usize = 4096 * AGENT_MEM_TANK_SLOTS.len();
static AGENT_MEM_TANKS_CREATED: AtomicUsize = AtomicUsize::new(0);
static AGENT_MEM_TANK_NEXT: AtomicUsize = AtomicUsize::new(0);
static AGENT_MEM_FAILED: AtomicBool = AtomicBool::new(false);

pub fn spawn_virtio_driver(elf_data: &[u8]) -> Result<(), &'static str> {
    print("[loader] Spawning virtio-blk driver agent...\n");
    let cnode_slot = AGENT_CNODE_SLOT + VIRTIO_DRIVER_AGENT_IDX * 10;
    let tcb_slot = AGENT_TCB_SLOT + VIRTIO_DRIVER_AGENT_IDX * 10;
    let frame_alloc_start = VIRTIO_DRIVER_FRAME_BASE;

    let image = elfplan::ElfImage::parse(elf_data, USER_SPACE_LIMIT)
        .map_err(|_| "invalid ELF")?;

    let vspace_phys = vspace_create();
    if vspace_phys == u64::MAX {
        return Err("failed to create VSpace");
    }

    if retype_tcb(tcb_slot) == u64::MAX {
        return Err("failed to allocate TCB");
    }
    if retype_cnode_into(cnode_slot, 12) == u64::MAX {
        return Err("failed to allocate CNode");
    }

    // Broker handoff FIRST so marker 3 strictly precedes any driver output:
    // the VirtioDevice capability is minted into the child CNode now.
    if libveridian::syscalls::virtio_bind(
        cnode_slot,
        libveridian::types::CHILD_CSPACE_VIRTIO_DEVICE_SLOT,
        crate::runtime::CPTR_POLICY_CAP,
        0,
    )
    .is_err()
    {
        return Err("virtio broker bind unavailable");
    }

    if cnode_mint(
        tcb_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_SLOT,
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        return Err("failed to inject TCB");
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
        return Err("failed to inject registry endpoint");
    }

    // ADR-0009 (10.6 addendum): the driver's provider role. The driver
    // CSpace has no untyped, so the loader provisions both objects and
    // mints them into the child — the self endpoint it registers as
    // `blk` (init slot 330; agent self-endpoint window 300+idx*10), and
    // the provider-server thread's TCB (init slot 232, next to the
    // driver's own 231).
    let provider_endpoint_slot = 300 + VIRTIO_DRIVER_AGENT_IDX * 10;
    if crate::runtime::retype_endpoint(provider_endpoint_slot) == u64::MAX {
        return Err("failed to allocate driver self endpoint");
    }
    if cnode_mint(
        provider_endpoint_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        libveridian::types::CapRights::RW.0 | libveridian::types::CapRights::GRANT.0,
        0,
    ) == u64::MAX
    {
        return Err("failed to inject driver self endpoint");
    }
    let provider_tcb_root_slot = AGENT_TCB_SLOT + VIRTIO_DRIVER_AGENT_IDX * 10 + 1;
    if retype_tcb(provider_tcb_root_slot) == u64::MAX {
        return Err("failed to allocate driver provider TCB");
    }
    if cnode_mint(
        provider_tcb_root_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT,
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        return Err("failed to inject driver provider TCB");
    }
    // The driver's client-role receive endpoint (the main thread receives
    // the VFS chunk streams on it; the provider thread serves `blk` on the
    // self endpoint — see ADR-0009's 10.6 addendum).
    let client_endpoint_slot = provider_endpoint_slot + 1;
    if crate::runtime::retype_endpoint(client_endpoint_slot) == u64::MAX {
        return Err("failed to allocate driver client endpoint");
    }
    if cnode_mint(
        client_endpoint_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT,
        libveridian::types::CapRights::RW.0,
        0,
    ) == u64::MAX
    {
        return Err("failed to inject driver client endpoint");
    }

    let mut current_frame_slot = frame_alloc_start;
    map_elf_image(&image, vspace_phys, &mut current_frame_slot)?;

    // Stack
    let stack_pages = 4u64;
    let stack_top = 0x7FFF_FFFF_0000;
    let stack_start = stack_top - stack_pages * 4096;
    for p in 0..stack_pages {
        let page_vaddr = stack_start + p * 4096;
        if retype_frame_4k_into(current_frame_slot) == u64::MAX {
            return Err("failed to allocate stack frame");
        }
        if vspace_map_frame(
            current_frame_slot,
            vspace_phys,
            page_vaddr,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            return Err("failed to map stack frame");
        }
        current_frame_slot += 1;
    }

    if tcb_create(tcb_slot, VIRTIO_DRIVER_AGENT_IDX) == u64::MAX {
        return Err("failed to create TCB thread");
    }
    if tcb_configure(tcb_slot, image.entry(), stack_top, vspace_phys, cnode_slot) == u64::MAX {
        return Err("failed to configure TCB");
    }
    if tcb_set_priority(tcb_slot, 128) == u64::MAX {
        return Err("failed to set TCB priority");
    }
    if tcb_start(tcb_slot) == u64::MAX {
        return Err("failed to start TCB");
    }
    print("[loader] virtio-blk driver spawned successfully!\n");
    Ok(())
}

fn check_agent_memory_budget(pages: usize) -> Result<(), &'static str> {
    if AGENT_MEM_FAILED.load(Ordering::Relaxed) {
        return Err("agent-memory provisioning stopped after prior failure; resources retained");
    }
    let allocated = AGENT_MEM_ALLOCATED_PAGES.load(Ordering::Relaxed);
    if pages > AGENT_MEM_TOTAL_PAGES.saturating_sub(allocated) {
        return Err("insufficient agent-memory pages");
    }
    let banked = AGENT_MEM_TANK_NEXT.load(Ordering::Relaxed);
    if pages > AGENT_MEM_TANK_CAPACITY.saturating_sub(banked) {
        return Err("insufficient agent-memory grant tank capacity");
    }
    Ok(())
}

fn provision_zeroed_region(
    vspace_phys: u64,
    base: u64,
    size: u64,
    frame_slot: u64,
) -> Result<(), &'static str> {
    let pages = (size / 4096) as usize;
    check_agent_memory_budget(pages)?;
    // A failed grant may retain an occupied slot; never retry it or revoke shared tanks.
    AGENT_MEM_FAILED.store(true, Ordering::Relaxed);
    let mut created = AGENT_MEM_TANKS_CREATED.load(Ordering::Relaxed);
    while created < AGENT_MEM_TANK_SLOTS.len() {
        if crate::runtime::retype_cnode_into(AGENT_MEM_TANK_SLOTS[created], 12) == u64::MAX {
            return Err("failed to allocate agent-memory grant tank");
        }
        created += 1;
        AGENT_MEM_TANKS_CREATED.store(created, Ordering::Relaxed);
    }
    for p in 0..pages {
        let page_vaddr = base + p as u64 * 4096;
        let allocated = AGENT_MEM_ALLOCATED_PAGES.load(Ordering::Relaxed);
        let src_idx = allocated / AGENT_MEM_SOURCE_PAGES;
        if crate::runtime::retype_frame_4k_from_into(
            veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS[src_idx],
            frame_slot,
        ) == u64::MAX
        {
            return Err("failed to retype agent-memory frame");
        }
        AGENT_MEM_ALLOCATED_PAGES.store(allocated + 1, Ordering::Relaxed);
        if frame_map(
            frame_slot,
            SCRATCH_VADDR,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            return Err("failed scratch map for agent memory");
        }
        unsafe { core::ptr::write_bytes(SCRATCH_VADDR as *mut u8, 0, 4096) };
        if frame_unmap(frame_slot) == u64::MAX {
            return Err("failed scratch unmap for agent memory");
        }
        if vspace_map_frame(
            frame_slot,
            vspace_phys,
            page_vaddr,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            return Err("failed to map agent memory into child vspace");
        }
        let tank_idx = AGENT_MEM_TANK_NEXT.load(Ordering::Relaxed);
        let tank_cptr = AGENT_MEM_TANK_SLOTS[tank_idx / 4096];
        if crate::runtime::cnode_move(frame_slot, tank_cptr, (tank_idx % 4096) as u64)
            == u64::MAX
        {
            return Err("failed to bank agent-memory grant cap");
        }
        AGENT_MEM_TANK_NEXT.store(tank_idx + 1, Ordering::Relaxed);
    }
    AGENT_MEM_FAILED.store(false, Ordering::Relaxed);
    Ok(())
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

pub fn spawn_agent(
    elf_data: &[u8],
    agent_kind: AgentKind,
    safetensors_data: Option<&[u8]>,
    agent_idx: u64,
) -> Result<(), &'static str> {
    let cnode_slot = 200 + agent_idx * 10;
    let tcb_slot = 201 + agent_idx * 10;

    let image = elfplan::ElfImage::parse(elf_data, USER_SPACE_LIMIT)
        .map_err(|_| "invalid ELF")?;
    if agent_kind == AgentKind::Llm
        && safetensors_data.filter(|data| !data.is_empty()).is_none()
    {
        return Err("missing LLM weights");
    }
    let heap_size = match agent_kind {
        AgentKind::Registry => 0,
        AgentKind::Llm => libveridian::types::LLM_HEAP_SIZE,
        AgentKind::Vision | AgentKind::VfsServer => libveridian::types::VISION_HEAP_SIZE,
    };
    let worker_pages = if agent_kind == AgentKind::Llm {
        libveridian::types::LLM_WORKER_COUNT
            * (libveridian::types::LLM_WORKER_STACK_SIZE / 4096) as usize
    } else {
        0
    };
    check_agent_memory_budget((heap_size / 4096) as usize + worker_pages)?;

    let vspace_phys = vspace_create();
    if vspace_phys == u64::MAX {
        return Err("failed to create VSpace");
    }

    if retype_tcb(tcb_slot) == u64::MAX {
        return Err("failed to allocate TCB");
    }

    if retype_cnode_into(cnode_slot, 12) == u64::MAX {
        // 12-bit radix = 4096 slots
        return Err("failed to allocate CNode");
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
        return Err("failed to inject TCB");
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
        return Err("failed to inject registry endpoint");
    }

    // 3. Self Endpoint (for incoming IPCs from other agents)
    let self_endpoint_slot = 300 + agent_idx * 10;
    if crate::runtime::retype_endpoint(self_endpoint_slot) == u64::MAX {
        return Err("failed to allocate self endpoint");
    }
    if cnode_mint(
        self_endpoint_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        libveridian::types::CapRights::RW.0 | libveridian::types::CapRights::GRANT.0,
        0,
    ) == u64::MAX
    {
        return Err("failed to inject self endpoint");
    }

    // 4. Scratch Frame (for Zero-Copy IPC) — keeps REVOKE: the kernel
    // requires it for cross-CSpace Frame cap transfers (the vision<->llm
    // shared-frame protocol), and GRANT for the delegation itself.
    let scratch_frame_slot = 301 + agent_idx * 10;
    if crate::runtime::retype_frame_4k_into(scratch_frame_slot) == u64::MAX {
        return Err("failed to allocate scratch frame");
    }
    if cnode_mint(
        scratch_frame_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SCRATCH_FRAME_SLOT,
        0xFFFF_FFFF,
        0,
    ) == u64::MAX
    {
        return Err("failed to inject scratch frame");
    }

    if agent_kind == AgentKind::Llm {
        let worker_tcb_root_base = 3500 + agent_idx * 32;
        let worker_notif_root_base = 3600 + agent_idx * 32;
        for worker in 0..libveridian::types::LLM_WORKER_COUNT as u64 {
            let root_tcb_slot = worker_tcb_root_base + worker;
            let child_tcb_slot = libveridian::types::CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT + worker;
            if retype_tcb(root_tcb_slot) == u64::MAX {
                return Err("failed to allocate LLM worker TCB");
            }
            if cnode_mint(
                root_tcb_slot,
                cnode_slot,
                child_tcb_slot,
                libveridian::types::CapRights::WRITE.0,
                0,
            ) == u64::MAX
            {
                return Err("failed to inject LLM worker TCB");
            }

            let root_notif_slot = worker_notif_root_base + worker;
            let child_notif_slot =
                libveridian::types::CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT + worker;
            if retype_notification(root_notif_slot) == u64::MAX {
                return Err("failed to allocate LLM worker notification");
            }
            if cnode_mint(
                root_notif_slot,
                cnode_slot,
                child_notif_slot,
                libveridian::types::CapRights::RW.0,
                0,
            ) == u64::MAX
            {
                return Err("failed to inject LLM worker notification");
            }
        }

        let done_notif_root_slot =
            worker_notif_root_base + libveridian::types::LLM_WORKER_COUNT as u64;
        if retype_notification(done_notif_root_slot) == u64::MAX {
            return Err("failed to allocate LLM done notification");
        }
        if cnode_mint(
            done_notif_root_slot,
            cnode_slot,
            libveridian::types::CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT,
            libveridian::types::CapRights::RW.0,
            0,
        ) == u64::MAX
        {
            return Err("failed to inject LLM done notification");
        }
    }

<<<<<<< HEAD
    let phoff = ehdr.e_phoff as usize;
    let phnum = ehdr.e_phnum as usize;

    let scratch_base = 0x7000_0000_0000;
    let mut current_frame_slot = if agent_kind == AgentKind::VfsServer {
        VFS_FRAME_BASE
    } else {
        FRAME_ALLOC_START + agent_idx * 1000
    };

    for i in 0..phnum {
        let phdr_offset = phoff + i * size_of::<Elf64_Phdr>();
        if phdr_offset + size_of::<Elf64_Phdr>() > elf_data.len() {
            print("[loader] Invalid program header offset\n");
            return;
        }
        let phdr = unsafe { &*(elf_data.as_ptr().add(phdr_offset) as *const Elf64_Phdr) };

        if phdr.p_type == 1 {
            // PT_LOAD
            let p_vaddr = phdr.p_vaddr;
            let p_filesz = phdr.p_filesz;
            let p_memsz = phdr.p_memsz;
            let p_offset = phdr.p_offset;

            let start_page = p_vaddr & !0xFFF;
            let end_page = (p_vaddr + p_memsz + 0xFFF) & !0xFFF;
            let pages = (end_page - start_page) / 4096;

            for p in 0..pages {
                let page_vaddr = start_page + p * 4096;

                if retype_frame_4k_into(current_frame_slot) == u64::MAX {
                    print("[loader] failed to allocate frame\n");
                    return;
                }

                if frame_map(
                    current_frame_slot,
                    scratch_base,
                    veridian_shared::syscall_abi::FRAME_MAP_WRITE,
                ) == u64::MAX
                {
                    print("[loader] failed to map scratch frame\n");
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
                    return;
                }

                current_frame_slot += 1;
            }
        }
    }
=======
    let mut current_frame_slot = if agent_kind == AgentKind::VfsServer {
        VFS_SERVER_FRAME_BASE
    } else {
        FRAME_ALLOC_START + agent_idx * 1000
    };
    map_elf_image(&image, vspace_phys, &mut current_frame_slot)?;
>>>>>>> integration/native-alpha

    if let Some(safetensors) = safetensors_data {
        let st_base = 0x6000_0000_0000u64;
        let st_pages = (safetensors.len() + 0xFFF) / 4096;
        for p in 0..st_pages {
            let page_vaddr = st_base + (p as u64) * 4096;

            if retype_frame_4k_into(current_frame_slot) == u64::MAX {
                return Err("failed to allocate frame for safetensors");
            }

            if frame_map(
                current_frame_slot,
                SCRATCH_VADDR,
                veridian_shared::syscall_abi::FRAME_MAP_WRITE,
            ) == u64::MAX
            {
                return Err("failed to map scratch frame for safetensors");
            }

            let offset = p * 4096;
            let copy_size = core::cmp::min(4096, safetensors.len() - offset);

            unsafe {
                core::ptr::write_bytes(SCRATCH_VADDR as *mut u8, 0, 4096);
                core::ptr::copy_nonoverlapping(
                    safetensors.as_ptr().add(offset),
                    SCRATCH_VADDR as *mut u8,
                    copy_size,
                );
            }

            if frame_unmap(current_frame_slot) == u64::MAX {
                return Err("failed to unmap scratch frame for safetensors");
            }

            let flags = veridian_shared::syscall_abi::FRAME_MAP_WRITE; // RW
            if vspace_map_frame(current_frame_slot, vspace_phys, page_vaddr, flags) == u64::MAX {
                return Err("failed to map safetensors frame into child vspace");
            }
            current_frame_slot += 1;
        }
    }

    // Allocate stack
    let stack_pages = 4;
    let stack_top = 0x7FFF_FFFF_0000;
    let stack_start = stack_top - (stack_pages * 4096);

    for p in 0..stack_pages {
        let page_vaddr = stack_start + p * 4096;
        if retype_frame_4k_into(current_frame_slot) == u64::MAX {
            return Err("failed to allocate stack frame");
        }
        let flags = veridian_shared::syscall_abi::FRAME_MAP_WRITE;
        if vspace_map_frame(current_frame_slot, vspace_phys, page_vaddr, flags) == u64::MAX {
            return Err("failed to map stack frame");
        }
        current_frame_slot += 1;
    }
    // ADR-0005 memory grant: pre-provision the child's heap (and the llm
    // worker stacks) from the dedicated agent-memory untypeds. Failure is
    // fatal to the spawn — an agent must never run on a partial heap.
<<<<<<< HEAD
    //
    // VfsServer is exempt: the crate carries no allocator — every buffer is
    // a static or stack frame (WRITE_STAGE, the 2 KiB serve buffer), so a
    // VISION_HEAP_SIZE grant would consume 512 AGENT_MEM pages the process
    // can never touch. Worse, on the full initramfs the llm grant exhausts
    // the pool first and this spawn would die here — the storage profile
    // would never see "[VFS] alive".
    if agent_kind != AgentKind::Registry && agent_kind != AgentKind::VfsServer {
        let heap_size = if agent_kind == AgentKind::Llm {
            libveridian::types::LLM_HEAP_SIZE
        } else {
            libveridian::types::VISION_HEAP_SIZE
        };
        if !provision_zeroed_region(
=======
    if agent_kind != AgentKind::Registry {
        provision_zeroed_region(
>>>>>>> integration/native-alpha
            vspace_phys,
            libveridian::types::AGENT_HEAP_BASE,
            heap_size,
            AGENT_MEM_GRANT_SLOT,
        )?;
        if agent_kind == AgentKind::Llm {
            for worker in 0..libveridian::types::LLM_WORKER_COUNT as u64 {
                provision_zeroed_region(
                    vspace_phys,
                    libveridian::types::LLM_WORKER_STACK_BASE
                        + worker * libveridian::types::LLM_WORKER_STACK_STRIDE,
                    libveridian::types::LLM_WORKER_STACK_SIZE,
                    AGENT_MEM_GRANT_SLOT,
                )?;
            }
        }
    }

    // Bind thread
    if tcb_create(tcb_slot, agent_idx) == u64::MAX {
        return Err("failed to create TCB thread");
    }

    // Configure and start TCB
    if tcb_configure(tcb_slot, image.entry(), stack_top, vspace_phys, cnode_slot) == u64::MAX {
        return Err("failed to configure TCB");
    }

    if tcb_set_priority(tcb_slot, 128) == u64::MAX {
        return Err("failed to set TCB priority");
    }

    if tcb_start(tcb_slot) == u64::MAX {
        return Err("failed to start TCB");
    }

    Ok(())
}
