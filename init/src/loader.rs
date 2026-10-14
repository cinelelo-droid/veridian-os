use crate::runtime::*;
use core::mem::size_of;
use core::sync::atomic::{AtomicUsize, Ordering};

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
const AGENT_TCB_SLOT: u64 = 201;
const FRAME_ALLOC_START: u64 = 500;
const AGENT_MEM_GRANT_SLOT: u64 = 490;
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

    for i in 0..phnum {
        let phdr_offset = phoff + i * size_of::<Elf64_Phdr>();
        if phdr_offset + size_of::<Elf64_Phdr>() > elf_data.len() {
            print("[loader] Invalid program header offset\n");
            return;
        }
        let phdr = unsafe { &*(elf_data.as_ptr().add(phdr_offset) as *const Elf64_Phdr) };
        if phdr.p_type != 1 {
            continue;
        }
        let start_page = phdr.p_vaddr & !0xFFF;
        let end_page = (phdr.p_vaddr + phdr.p_memsz + 0xFFF) & !0xFFF;
        let pages = ((end_page - start_page) / 4096) as u64;
        for p in 0..pages {
            let page_vaddr = start_page + p * 4096;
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
                let file_off_base = phdr.p_offset + (page_vaddr - phdr.p_vaddr);
                let copy_file_end = phdr.p_offset + phdr.p_filesz;
                for byte in 0..4096usize {
                    let file_pos = file_off_base + byte as u64;
                    if file_pos < copy_file_end {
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

/// ADR-0005 memory grant: pre-provision a zeroed RW region in the child
/// VSpace from the dedicated agent-memory untypeds. Per page: retype,
/// zero through the scratch mapping, map into the child, then revoke the
/// frame cap so the CNode slot is recycled — the mapping lives in the
/// child's page tables and the FrameObject registry, and the child holds
/// mapped memory, not caps.
fn provision_zeroed_region(vspace_phys: u64, base: u64, size: u64, frame_slot: u64) -> bool {
    const SCRATCH: u64 = 0x7000_0000_0000;
    let pages = size / 4096;
    for p in 0..pages {
        let page_vaddr = base + p * 4096;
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
            return false;
        }
        if frame_map(
            frame_slot,
            SCRATCH,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            print("[loader] failed scratch map for agent memory\n");
            return false;
        }
        unsafe { core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096) };
        if frame_unmap(frame_slot) == u64::MAX {
            print("[loader] failed scratch unmap for agent memory\n");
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
            return false;
        }
        if libveridian::syscalls::cnode_revoke(frame_slot) == u64::MAX {
            print("[loader] failed to recycle agent-memory grant slot\n");
            return false;
        }
    }
    true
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
) {
    let cnode_slot = 200 + agent_idx * 10;
    let tcb_slot = 201 + agent_idx * 10;

    print("[loader] Spawning agent...\n");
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
        // 12-bit radix = 4096 slots
        print("[loader] Failed to allocate CNode\n");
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
        return;
    }

    // 3. Self Endpoint (for incoming IPCs from other agents)
    let self_endpoint_slot = 300 + agent_idx * 10;
    if crate::runtime::retype_endpoint(self_endpoint_slot) == u64::MAX {
        print("[loader] Failed to allocate Self Endpoint\n");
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
        return;
    }

    // 4. Scratch Frame (for Zero-Copy IPC) — keeps REVOKE: the kernel
    // requires it for cross-CSpace Frame cap transfers (the vision<->llm
    // shared-frame protocol), and GRANT for the delegation itself.
    let scratch_frame_slot = 301 + agent_idx * 10;
    if crate::runtime::retype_frame_4k_into(scratch_frame_slot) == u64::MAX {
        print("[loader] Failed to allocate Scratch Frame\n");
        return;
    }
    if cnode_mint(
        scratch_frame_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SCRATCH_FRAME_SLOT,
        0xFFFF_FFFF,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject Scratch Frame\n");
        return;
    }

    if agent_kind == AgentKind::Llm {
        let worker_tcb_root_base = 3500 + agent_idx * 32;
        let worker_notif_root_base = 3600 + agent_idx * 32;
        for worker in 0..libveridian::types::LLM_WORKER_COUNT as u64 {
            let root_tcb_slot = worker_tcb_root_base + worker;
            let child_tcb_slot = libveridian::types::CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT + worker;
            if retype_tcb(root_tcb_slot) == u64::MAX {
                print("[loader] Failed to allocate LLM worker TCB\n");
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
                return;
            }

            let root_notif_slot = worker_notif_root_base + worker;
            let child_notif_slot =
                libveridian::types::CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT + worker;
            if retype_notification(root_notif_slot) == u64::MAX {
                print("[loader] Failed to allocate LLM worker notification\n");
                return;
            }
            if cnode_mint(
                root_notif_slot,
                cnode_slot,
                child_notif_slot,
                libveridian::types::CapRights::RW.0,
                0,
            ) == u64::MAX
            {
                print("[loader] Failed to inject LLM worker notification\n");
                return;
            }
        }

        let done_notif_root_slot =
            worker_notif_root_base + libveridian::types::LLM_WORKER_COUNT as u64;
        if retype_notification(done_notif_root_slot) == u64::MAX {
            print("[loader] Failed to allocate LLM done notification\n");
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
            return;
        }
    }

    let phoff = ehdr.e_phoff as usize;
    let phnum = ehdr.e_phnum as usize;

    let scratch_base = 0x7000_0000_0000;
    let mut current_frame_slot = FRAME_ALLOC_START + agent_idx * 1000;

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

    if let Some(safetensors) = safetensors_data {
        let st_base = 0x6000_0000_0000u64;
        let st_pages = (safetensors.len() + 0xFFF) / 4096;
        for p in 0..st_pages {
            let page_vaddr = st_base + (p as u64) * 4096;

            if retype_frame_4k_into(current_frame_slot) == u64::MAX {
                print("[loader] failed to allocate frame for safetensors\n");
                return;
            }

            if frame_map(
                current_frame_slot,
                scratch_base,
                veridian_shared::syscall_abi::FRAME_MAP_WRITE,
            ) == u64::MAX
            {
                print("[loader] failed to map scratch frame for safetensors\n");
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
                return;
            }

            let flags = veridian_shared::syscall_abi::FRAME_MAP_WRITE; // RW
            if vspace_map_frame(current_frame_slot, vspace_phys, page_vaddr, flags) == u64::MAX {
                print("[loader] failed to map safetensors frame into child vspace\n");
                return;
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
            print("[loader] failed to allocate stack frame\n");
            return;
        }
        let flags = veridian_shared::syscall_abi::FRAME_MAP_WRITE;
        if vspace_map_frame(current_frame_slot, vspace_phys, page_vaddr, flags) == u64::MAX {
            print("[loader] failed to map stack frame\n");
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
                    return;
                }
            }
        }
    }

    // Bind thread
    if tcb_create(tcb_slot, agent_idx) == u64::MAX {
        print("[loader] failed to create TCB thread\n");
        return;
    }

    // Configure and start TCB
    if tcb_configure(tcb_slot, ehdr.e_entry, stack_top, vspace_phys, cnode_slot) == u64::MAX {
        print("[loader] failed to configure TCB\n");
        return;
    }

    if tcb_set_priority(tcb_slot, 128) == u64::MAX {
        print("[loader] failed to set priority\n");
        return;
    }

    if tcb_start(tcb_slot) == u64::MAX {
        print("[loader] failed to start TCB\n");
        return;
    }

    print("[loader] LLM Agent spawned successfully!\n");
}

/// Lane-01 `run <name>` (shell UX): spawn a generic component by name.
///
/// Unlike `spawn_agent` — which derives every root-CNode slot from a
/// boot-time `agent_idx` and grants a kind-sized heap from the fixed
/// AGENT_MEM untypeds — a `run`-spawned component takes its slots from
/// the caller's dedicated dynamic-spawn row and recycles ONE root frame
/// slot for every mapped page (the provision_zeroed_region pattern:
/// the mapping lives in the child's page tables and the FrameObject
/// registry; the child holds mapped memory, not caps). This keeps the
/// whole component inside a handful of root slots instead of a
/// 1000-slot frame window the 12-bit root CNode cannot spare.
///
/// Heap: `heap_pages` pages are granted at AGENT_HEAP_BASE from the
/// bootstrap untyped via the same recycling slot — bounded and
/// independent of the (typically exhausted) AGENT_MEM pool. Pass 0 to
/// skip the grant entirely.
///
/// Returns true only when the component's TCB was started.
pub fn spawn_component(
    elf_data: &[u8],
    cnode_slot: u64,
    tcb_slot: u64,
    endpoint_slot: u64,
    scratch_slot: u64,
    recycle_slot: u64,
    arg0: u64,
    heap_pages: u64,
) -> bool {
    print("[loader] Spawning component (dynamic, run-mediated)...\n");
    if elf_data.len() < size_of::<Elf64_Ehdr>() {
        print("[loader] ELF too small\n");
        return false;
    }
    let ehdr = unsafe { &*(elf_data.as_ptr() as *const Elf64_Ehdr) };

    let vspace_phys = vspace_create();
    if vspace_phys == u64::MAX {
        print("[loader] Failed to create VSpace\n");
        return false;
    }
    if retype_tcb(tcb_slot) == u64::MAX {
        print("[loader] Failed to allocate TCB\n");
        return false;
    }
    if retype_cnode_into(cnode_slot, 12) == u64::MAX {
        print("[loader] Failed to allocate CNode\n");
        return false;
    }

    // Same CHILD_CSPACE contract as spawn_agent: self TCB (WRITE only),
    // registry endpoint (WRITE), self endpoint (RW|GRANT), scratch frame.
    if cnode_mint(
        tcb_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_SLOT,
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject TCB\n");
        return false;
    }
    if cnode_mint(
        CPTR_REGISTRY_ENDPOINT,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_REGISTRY_SLOT,
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject Registry Endpoint\n");
        return false;
    }
    if crate::runtime::retype_endpoint(endpoint_slot) == u64::MAX {
        print("[loader] Failed to allocate Self Endpoint\n");
        return false;
    }
    if cnode_mint(
        endpoint_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        libveridian::types::CapRights::RW.0 | libveridian::types::CapRights::GRANT.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject Self Endpoint\n");
        return false;
    }
    if crate::runtime::retype_frame_4k_into(scratch_slot) == u64::MAX {
        print("[loader] Failed to allocate Scratch Frame\n");
        return false;
    }
    if cnode_mint(
        scratch_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SCRATCH_FRAME_SLOT,
        0xFFFF_FFFF,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject Scratch Frame\n");
        return false;
    }

    // Map a page into the child through `recycle_slot`: retype, fill via
    // the init-side scratch window, map into the child VSpace, then
    // revoke the root cap so the slot is free for the next page.
    // `src_len == 0` means "no file bytes" (stack/heap/BSS pages).
    let scratch_base = 0x7000_0000_0000;
    let map_page = |vspace_phys: u64,
                    page_vaddr: u64,
                    src_off: u64,
                    dst_off: u64,
                    src_len: u64,
                    flags: u64,
                    elf_data: &[u8]| -> bool {
        if retype_frame_4k_into(recycle_slot) == u64::MAX {
            print("[loader] failed to retype component frame\n");
            return false;
        }
        if frame_map(
            recycle_slot,
            scratch_base,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            print("[loader] failed component scratch map\n");
            let _ = cnode_revoke(recycle_slot);
            return false;
        }
        unsafe {
            core::ptr::write_bytes(scratch_base as *mut u8, 0, 4096);
            if src_len > 0 && src_off + src_len <= elf_data.len() as u64 && dst_off + src_len <= 4096
            {
                core::ptr::copy_nonoverlapping(
                    elf_data.as_ptr().add(src_off as usize),
                    (scratch_base + dst_off) as *mut u8,
                    src_len as usize,
                );
            }
        }
        if frame_unmap(recycle_slot) == u64::MAX {
            print("[loader] failed component scratch unmap\n");
            let _ = cnode_revoke(recycle_slot);
            return false;
        }
        if vspace_map_frame(recycle_slot, vspace_phys, page_vaddr, flags) == u64::MAX {
            print("[loader] failed to map frame into component vspace\n");
            let _ = cnode_revoke(recycle_slot);
            return false;
        }
        if cnode_revoke(recycle_slot) == u64::MAX {
            print("[loader] failed to recycle component frame slot\n");
            return false;
        }
        true
    };

    let phoff = ehdr.e_phoff as usize;
    let phnum = ehdr.e_phnum as usize;
    for i in 0..phnum {
        let phdr_offset = phoff + i * size_of::<Elf64_Phdr>();
        if phdr_offset + size_of::<Elf64_Phdr>() > elf_data.len() {
            print("[loader] Invalid program header offset\n");
            return false;
        }
        let phdr = unsafe { &*(elf_data.as_ptr().add(phdr_offset) as *const Elf64_Phdr) };
        if phdr.p_type != 1 {
            continue;
        }
        let start_page = phdr.p_vaddr & !0xFFF;
        let end_page = (phdr.p_vaddr + phdr.p_memsz + 0xFFF) & !0xFFF;
        let pages = (end_page - start_page) / 4096;
        for p in 0..pages {
            let page_vaddr = start_page + p * 4096;
            // Same partial-page math as spawn_agent: the file-backed
            // window inside this page is [copy_start, copy_end).
            let copy_start = core::cmp::max(phdr.p_vaddr, page_vaddr);
            let copy_end = core::cmp::min(phdr.p_vaddr + phdr.p_filesz, page_vaddr + 4096);
            let (src_off, dst_off, src_len) = if copy_start < copy_end {
                (
                    phdr.p_offset + (copy_start - phdr.p_vaddr),
                    copy_start - page_vaddr,
                    copy_end - copy_start,
                )
            } else {
                (0, 0, 0)
            };
            let mut flags = 0;
            if phdr.p_flags & 1 != 0 {
                flags |= veridian_shared::syscall_abi::FRAME_MAP_EXEC;
            }
            if phdr.p_flags & 2 != 0 {
                flags |= veridian_shared::syscall_abi::FRAME_MAP_WRITE;
            }
            if !map_page(vspace_phys, page_vaddr, src_off, dst_off, src_len, flags, elf_data) {
                return false;
            }
        }
    }

    // Stack: 4 pages at the canonical top, RW.
    let stack_pages = 4u64;
    let stack_top = 0x7FFF_FFFF_0000;
    let stack_start = stack_top - stack_pages * 4096;
    for p in 0..stack_pages {
        if !map_page(
            vspace_phys,
            stack_start + p * 4096,
            0,
            0,
            0,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
            elf_data,
        ) {
            print("[loader] failed component stack frame\n");
            return false;
        }
    }

    // Bounded heap grant at AGENT_HEAP_BASE from the bootstrap untyped —
    // retype directly from CPTR_BOOTSTRAP_UNTYPED into the recycling
    // slot so the AGENT_MEM pool is never touched.
    for p in 0..heap_pages {
        let page_vaddr = libveridian::types::AGENT_HEAP_BASE + p * 4096;
        if !map_page(
            vspace_phys,
            page_vaddr,
            0,
            0,
            0,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
            elf_data,
        ) {
            print("[loader] failed component heap frame\n");
            return false;
        }
    }

    if tcb_create(tcb_slot, arg0) == u64::MAX {
        print("[loader] failed to create component TCB\n");
        return false;
    }
    if tcb_configure(tcb_slot, ehdr.e_entry, stack_top, vspace_phys, cnode_slot) == u64::MAX {
        print("[loader] failed to configure component TCB\n");
        return false;
    }
    if tcb_set_priority(tcb_slot, 128) == u64::MAX {
        print("[loader] failed to set component priority\n");
        return false;
    }
    if tcb_start(tcb_slot) == u64::MAX {
        print("[loader] failed to start component TCB\n");
        return false;
    }
    print("[loader] Component spawned successfully!\n");
    true
}
