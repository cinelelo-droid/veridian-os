use crate::runtime::*;
use core::mem::size_of;
use core::sync::atomic::{AtomicUsize, Ordering};
use veridian_shared::ddenv::*;
use veridian_shared::inventory::*;
use veridian_shared::syscall_abi::{
    AUTHORITY_GRANT_VM_HOSTING, CAP_RIGHT_READ, CAP_RIGHT_WRITE, CLAIM_ACCESS_EXCLUSIVE,
    CSPACE_IOPORT_SLOT, CSPACE_SELF_SLOT, DEVICE_NS_AUTHORITY, DEVICE_NS_PCI_BDF,
    DEVICE_NS_PLATFORM, SYS_CALL, SYS_IOPORT_ENABLE,
};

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
                libveridian::types::CapRights::ALL.0,
                0,
            ) == u64::MAX
        {
            print("[loader] Failed to inject vfs ready notif\n");
            return;
        }
        // The bridge mailbox frame (shared page) + request/reply
        // doorbells — init maps the same frame at VFS_MBX_INIT_VADDR
        // and forwards the server's mailbox ops onto the provider's
        // door endpoint.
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
                libveridian::types::CapRights::ALL.0,
                0,
            ) == u64::MAX
        {
            print("[loader] Failed to inject vfs mailbox frame\n");
            return;
        }
        if crate::runtime::retype_endpoint(VFS_MBX_EP) == u64::MAX {
            print("[loader] Failed to retype vfs bridge ep\n");
            return;
        }
        if crate::runtime::retype_notification(VFS_MBX_REQ_NOTIF) == u64::MAX
            || cnode_mint(
                VFS_MBX_REQ_NOTIF,
                cnode_slot,
                libveridian::types::CHILD_CSPACE_MBX_REQ_NOTIF_SLOT,
                libveridian::types::CapRights::ALL.0,
                0,
            ) == u64::MAX
            || crate::runtime::retype_notification(VFS_MBX_RSP_NOTIF) == u64::MAX
            || cnode_mint(
                VFS_MBX_RSP_NOTIF,
                cnode_slot,
                libveridian::types::CHILD_CSPACE_MBX_RSP_NOTIF_SLOT,
                libveridian::types::CapRights::ALL.0,
                0,
            ) == u64::MAX
        {
            print("[loader] Failed to inject vfs mailbox doorbells\n");
            return;
        }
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
    /// First init-root slot of the domain's staging window: every
    /// staged child page (ELF/stack/DDENV) consumes one slot — the
    /// frame cap must outlive the mapping, since revoking it reclaims
    /// the frame object and tears the child's PTE down (same rule as
    /// `spawn_agent`'s `current_frame_slot` bump).
    pub stage_slot: u64,
    /// Mint the bootstrap Untyped at child slot 1 (Minimal-root shape —
    /// the domain retypes its own objects: notifications, frames).
    pub grant_untyped: bool,
    /// Declared device requests (≤ `DDENV_MAX_DEVICES`).
    pub requests: &'static [DomainDeviceRequest],
    /// Sync channel minted into the child before start when the spec
    /// carries a post-spawn choreography (see `start_domain_choreo`).
    pub sync: Option<DomainSyncNotifs>,
    /// 27.3 (P27-R5): optional service plumbing — when `Some`, the
    /// loader mints the four-cap service set (registry EP copy, service
    /// endpoint, provider TCB, client endpoint) into the
    /// `DOMAIN_SERVICE_*` child band before start.
    pub service: Option<DomainServiceSpec>,
}

/// The declarative driver-domain table.
///
/// Slot budget (init root CNode, radix 12): the `agent_idx`-style
/// cnode/tcb pair continues from the existing spawns (idx 5, 6, 7, 8 →
/// 250/251, 260/261, 270/271, 280/281); anchors live at 400..420 (with a
/// second band at 445..449 between the vmm_smoke staging tail and the
/// choreography slots) and the per-page staging windows at 282..299 /
/// 342..399 / 420..444 / 465..489 — all inside the free bands around the
/// agent self-endpoint/scratch range (300..341) and
/// `AGENT_MEM_GRANT_SLOT` (490), and clear of the domain choreography
/// slots (450..453 = 24.6b tcg; 454..457 = 27.5 service) and the
/// validate-time claim windows (460..464);
/// domain-service staging objects (27.3) occupy a spec's own stride
/// tail (272..274 for the `270/271` pair — the legacy provider TCB at
/// 232 in the `230/231` stride is the precedent).
///
/// 28.1 (P28-R5): the claims-free `vfs_server.elf` service domain takes
/// the skipped idx-4 stride — pair 240/241, service staging tail
/// 242..247, anchor base 248 declared but never minted (zero requests).
/// Its staging window is the fresh band 600..639 (above the agent
/// frame-staging floor 500 + idx*1000, below the console objects at
/// 1000..).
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
    // stream B codes against.
    DriverDomainSpec {
        elf_name: "vmm_smoke.elf",
        cnode_slot: 250,
        tcb_slot: 251,
        anchor_base: 400,
        stage_slot: 420,
        grant_untyped: true,
        requests: &[DomainDeviceRequest {
            namespace: DEVICE_NS_AUTHORITY as u8,
            record_id: 0,
            class: DDENV_CLASS_AUTHORITY,
            class_tag: AUTHORITY_GRANT_VM_HOSTING as u16,
            access: CLAIM_ACCESS_EXCLUSIVE as u8,
            base_slot: veridian_shared::slot_layout::CHILD_CSPACE_VMM_AUTHORITY_SLOT as u16,
        }],
        sync: None,
        service: None,
    },
    // tcg_driver: claims the declared TCG test device (ns=1,id=0) —
    // the 24.6 demo claim→DDENV→driver path. Window at 32: IoMem@32,
    // Interrupt@33, VirtioDevice handle@34.
    DriverDomainSpec {
        elf_name: "tcg_driver.elf",
        cnode_slot: 260,
        tcb_slot: 261,
        anchor_base: 408,
        stage_slot: 465,
        grant_untyped: true,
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
        sync: Some(DomainSyncNotifs {
            init_i2d_slot: TCG_I2D_SLOT,
            child_i2d_slot: 41,
            init_d2i_slot: TCG_D2I_SLOT,
            child_d2i_slot: 42,
        }),
        service: None,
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
        cnode_slot: 270,
        tcb_slot: 271,
        anchor_base: 416,
        stage_slot: 342,
        grant_untyped: true,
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
        // the domain's evidence legs). Child slots 67/68 sit between
        // the claim window (64..66) and the DOMAIN_SERVICE_* band
        // (96..102); the driver's evidence DmaDomain lands at 69
        // (DOMAIN_DMA_EVIDENCE_SLOT — 27.8/F-4).
        sync: Some(DomainSyncNotifs {
            init_i2d_slot: SVC_I2D_SLOT,
            child_i2d_slot: 67,
            init_d2i_slot: SVC_D2I_SLOT,
            child_d2i_slot: 68,
        }),
        // 27.3 (P27-R5): the `blk` service plumbing — the loader mints
        // the registry-EP copy, service endpoint, provider TCB, and
        // client endpoint into the DOMAIN_SERVICE_* band (child cptrs
        // 96..99), staged through init-root slots 272..274 (this
        // domain's stride tail — the legacy provider TCB sits at 232
        // in the 230/231 stride). The claim window owns 64..66 (27.6's
        // authored Interrupt slot + DMA authority + handle) — disjoint
        // from the service band, the sync pair 67/68, the evidence
        // DmaDomain slot 69, anchors 416.., staging 342..399, choreo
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
    DriverDomainSpec {
        elf_name: "e1000_claim_stub.elf",
        cnode_slot: 280,
        tcb_slot: 281,
        anchor_base: 445,
        stage_slot: 282,
        grant_untyped: true,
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
    // the console objects (CPTR_CON_* at 1000..).
    DriverDomainSpec {
        elf_name: "vfs_server.elf",
        cnode_slot: 240,
        tcb_slot: 241,
        anchor_base: 248,
        stage_slot: 600,
        grant_untyped: true,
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
///   - stage frames (`stage_slot..stage_hi`) — reclaim's unmap-then-free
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
    for slot in spec.stage_slot..stage_hi {
        let _ = cnode_revoke(slot);
    }
    if tcb_created {
        let _ = tcb_delete(spec.tcb_slot);
    }
    let _ = cnode_revoke(spec.tcb_slot);
    let _ = cnode_revoke(spec.cnode_slot);
}

pub fn spawn_driver_domain(elf_data: &[u8], spec: &DriverDomainSpec) -> bool {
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
    let mut resolved = [None; DDENV_MAX_DEVICES];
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
            ResolvedClaim::Device { window_len, .. } => window_len,
            ResolvedClaim::Authority { .. } => 1,
        };
        let base = req.base_slot as usize;
        let end = base + len as usize;
        // Slots 0 (self CNode) and 1 (bootstrap Untyped) are provisioned
        // bootstrap state — a claim window may never cover them.
        if base < 2 || end > 4096 {
            print("[loader] request window out of child CNode range; denied\n");
            return false;
        }
        for (j, other) in spec.requests.iter().enumerate().take(i) {
            let ob = other.base_slot as usize;
            let olen = match resolved[j] {
                Some(ResolvedClaim::Device { window_len, .. }) => window_len,
                Some(ResolvedClaim::Authority { .. }) => 1,
                None => 0,
            };
            let oe = ob + olen as usize;
            if base < oe && ob < end {
                print("[loader] request windows overlap; denied\n");
                return false;
            }
        }
        resolved[i] = Some(res);
    }

    // 2. Child objects: TCB cap + radix-12 root CNode. The cnode
    //    cap lives in init's root at spec.cnode_slot — the claim's
    //    target_cnode_cptr.
    if retype_tcb(spec.tcb_slot) == u64::MAX {
        print("[loader] Failed to allocate TCB\n");
        spawn_unwind(spec, spec.stage_slot, 0, false);
        return false;
    }
    if retype_cnode_into(spec.cnode_slot, 12) == u64::MAX {
        print("[loader] Failed to allocate CNode\n");
        spawn_unwind(spec, spec.stage_slot, 0, false);
        return false;
    }

    // 3. Minimal-root shape: self CNode cap at slot 0, bootstrap
    //    Untyped at slot 1 (ADR-0005 — same shape the kernel's
    //    create_minimal_root_cspace authors).
    if cnode_mint(
        spec.cnode_slot,
        spec.cnode_slot,
        0,
        libveridian::types::CapRights::ALL.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject self CNode cap\n");
        spawn_unwind(spec, spec.stage_slot, 0, false);
        return false;
    }
    if spec.grant_untyped
        && cnode_mint(
            CPTR_BOOTSTRAP_UNTYPED,
            spec.cnode_slot,
            1,
            libveridian::types::CapRights::ALL.0,
            0,
        ) == u64::MAX
    {
        print("[loader] Failed to inject bootstrap Untyped\n");
        spawn_unwind(spec, spec.stage_slot, 0, false);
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
        spawn_unwind(spec, spec.stage_slot, 0, false);
        return false;
    }
    let stack_pages = 4u64;
    let stack_top = 0x7FFF_FFFF_0000;
    let stack_start = stack_top - stack_pages * 4096;
    if tcb_create(spec.tcb_slot, DDENV_MAP_VADDR) == u64::MAX {
        print("[loader] failed to create domain TCB thread\n");
        spawn_unwind(spec, spec.stage_slot, 0, true);
        return false;
    }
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
        spawn_unwind(spec, spec.stage_slot, 0, true);
        return false;
    }

    // 5. Map the ELF + stack through the staging window — one slot per
    //    page, kept live: the cap is the frame object's only handle, so
    //    revoking it would reclaim the frame and unmap the child page.
    const SCRATCH: u64 = 0x7000_0000_0000;
    let mut stage = spec.stage_slot;
    let phoff = ehdr.e_phoff as usize;
    let phnum = ehdr.e_phnum as usize;
    for i in 0..phnum {
        let phdr_offset = phoff + i * size_of::<Elf64_Phdr>();
        if phdr_offset + size_of::<Elf64_Phdr>() > elf_data.len() {
            print("[loader] Invalid program header offset\n");
            spawn_unwind(spec, stage, 0, true);
            return false;
        }
        let phdr = unsafe { &*(elf_data.as_ptr().add(phdr_offset) as *const Elf64_Phdr) };
        if phdr.p_type != 1 {
            continue;
        }
        let start_page = phdr.p_vaddr & !0xFFF;
        let end_page = (phdr.p_vaddr + phdr.p_memsz + 0xFFF) & !0xFFF;
        for page_vaddr in (start_page..end_page).step_by(4096) {
            if retype_frame_4k_into(stage) == u64::MAX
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
                    if file_pos < copy_file_end {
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
        if retype_frame_4k_into(stage) == u64::MAX
            || vspace_map_frame(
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
                env.corroborate(
                    i,
                    inventory,
                    resolved[i].unwrap(),
                    req.namespace,
                    req.record_id,
                    req.class,
                    req.access,
                    req.base_slot,
                    generation,
                );
                claimed += 1;
                // 27.6 (P27-R7): name the delivered claim window — when
                // the join authored a probed ISA line onto the record,
                // the claim-installed Interrupt cap shows up here as
                // an `irq=<line>@<slot>` pair (the authoring slice's
                // delivery evidence ends at this DDENV view).
                print("[loader] claim delivered gen=");
                tcg_print_u64(u64::from(generation));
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
            Err(_) => {
                print("[loader] device claim failed; spawn denied\n");
                spawn_unwind(spec, stage, claimed, true);
                return false;
            }
        }
    }

    // 7. DDENV page: author through the scratch mapping, install
    //    read-only at DDENV_MAP_VADDR, drop init's frame cap.
    if retype_frame_4k_into(stage) == u64::MAX
        || frame_map(stage, SCRATCH, veridian_shared::syscall_abi::FRAME_MAP_WRITE) == u64::MAX
    {
        print("[loader] failed DDENV staging frame\n");
        spawn_unwind(spec, stage + 1, claimed, true);
        return false;
    }
    unsafe {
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
    if let Some(sync) = spec.sync {
        if retype_notification(sync.init_i2d_slot) == u64::MAX
            || retype_notification(sync.init_d2i_slot) == u64::MAX
            || cnode_mint(
                sync.init_i2d_slot,
                spec.cnode_slot,
                sync.child_i2d_slot,
                libveridian::types::CapRights::ALL.0,
                0,
            ) == u64::MAX
            || cnode_mint(
                sync.init_d2i_slot,
                spec.cnode_slot,
                sync.child_d2i_slot,
                libveridian::types::CapRights::ALL.0,
                0,
            ) == u64::MAX
        {
            print("[loader] failed to install sync notifications\n");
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
        if retype_endpoint(service.endpoint_slot) == u64::MAX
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
        if retype_tcb(service.provider_tcb_slot) == u64::MAX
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
        if retype_endpoint(service.client_endpoint_slot) == u64::MAX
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
        if retype_notification(service.req_notif_slot) == u64::MAX
            || cnode_mint(
                service.req_notif_slot,
                spec.cnode_slot,
                veridian_shared::slot_layout::DOMAIN_SERVICE_REQ_NOTIF_SLOT,
                libveridian::types::CapRights::ALL.0,
                0,
            ) == u64::MAX
            || retype_notification(service.rsp_notif_slot) == u64::MAX
            || cnode_mint(
                service.rsp_notif_slot,
                spec.cnode_slot,
                veridian_shared::slot_layout::DOMAIN_SERVICE_RSP_NOTIF_SLOT,
                libveridian::types::CapRights::ALL.0,
                0,
            ) == u64::MAX
            // 27.5/27.6 IRQ leg target — bound by the driver only when
            // the claim window delivered an Interrupt cap. 28.7/F-10:
            // unconditional by ruling (uniform band shape); inert when
            // unbound — one Notification object, documented bound.
            || retype_notification(service.irq_notif_slot) == u64::MAX
            || cnode_mint(
                service.irq_notif_slot,
                spec.cnode_slot,
                veridian_shared::slot_layout::DOMAIN_SERVICE_IRQ_NOTIF_SLOT,
                libveridian::types::CapRights::ALL.0,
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

// ── Phase 24.6b TCG revoke/re-claim choreography ────────────────────
//
// The claim→DDENV→driver path is exercised end-to-end under QEMU TCG.
// init owns the `BROKER_FACING` anchors, so the
// anchor-revoke → cap-death → fresh-re-claim half of the evidence
// chain is driven from here on a dedicated helper thread (init's own
// cspace/vspace), paced by the sync notifications minted at spawn.
//
// The IRQ evidence is real hardware-in-the-loop under TCG: the runner
// (tools/run-r24-6b-tcg.sh) attaches a QEMU `isa-serial` at iobase
// 0x3e8 wired to GSI 11 — the TCG test device's declared ISA line.
// This thread toggles the UART's IER so its IRQ pin produces a rising
// edge through the IOAPIC (vector 43 → mask-on-arrival → bound
// notification signal), once for the first claim generation and once
// after re-claim.

/// Init-root slots reserved for the tcg_driver choreography: the two
/// sync-notification caps, the choreography TCB, and the minted UART
/// IoPort cap (ports 0x3e8–0x3e9). 450..453 sit in the free band
/// between the domain anchor/stage window (400..421) and
/// `AGENT_MEM_GRANT_SLOT` (490).
const TCG_I2D_SLOT: u64 = 450;
const TCG_D2I_SLOT: u64 = 451;
const TCG_CHOREO_TCB: u64 = 452;
const TCG_UART_IOPORT: u64 = 453;

/// Init-root slots for the 27.5 service-domain choreography: the sync
/// notification pair, the choreography TCB, and a reserved no-op
/// revoke target. SVC_DRAIN_SLOT exists because the driver's evidence
/// DmaDomain (a CDT child of the claim authority) lands in
/// `pending_reclaim` at anchor-revoke — `free_dma_domain` refuses a
/// non-Quiesced domain — and `drain_pending_reclaim` only runs at the
/// top of a subsequent SYS_CNODE_REVOKE. One revoke on an empty slot
/// forces that drain so the claim leaves RevokeIndeterminate before
/// the gen-2 re-claim.
const SVC_I2D_SLOT: u64 = 454;
const SVC_D2I_SLOT: u64 = 455;
const SVC_CHOREO_TCB: u64 = 456;
const SVC_DRAIN_SLOT: u64 = 457;
/// 27.5: yield-only liveness pacer. `schedule_next_timer` programs
/// `set_oneshot(0)` — the LAPIC timer OFF — whenever the last runnable
/// thread blocks while no near timer event is pending; once the tick
/// dies `local_ticks` freezes and every armed IPC deadline on the svc
/// path hangs forever (`arm_ipc_timeout` pushes to the heap but never
/// re-arms the hardware). A permanently-runnable thread keeps
/// `ready_count > 0` at every switch, so the oneshot is always armed
/// and armed waits always lapse.
const SVC_PACER_TCB: u64 = 458;
/// 27.5: init-root original of the vfs "mounted + serving" doorbell —
/// spawn_agent mints a copy into the child's CSpace (slot
/// CHILD_CSPACE_READY_NOTIF_SLOT) so the server signals readiness on a
/// latching notification instead of an IPC reply-binding.
const VFS_READY_NOTIF_SLOT: u64 = 459;
/// init-root staging for the vfs mailbox bridge: the shared frame,
/// the request/reply doorbell originals (child copies at
/// CHILD_CSPACE_MBX_*_NOTIF_SLOT), the bridge's reply endpoint, and
/// the bridge thread's TCB. Latching-notif + shared-memory transport —
/// the same wedge-immune class the in-domain session uses.
const VFS_MBX_FRAME_SLOT: u64 = 491;
const VFS_MBX_REQ_NOTIF: u64 = 492;
const VFS_MBX_RSP_NOTIF: u64 = 493;
const VFS_MBX_EP: u64 = 494;
const SVC_VFS_BRIDGE_TCB: u64 = 495;
/// init's own mapping of the bridge mailbox page — request words at
/// offset 0, reply words at offset 64.
const VFS_MBX_INIT_VADDR: u64 = 0x0000_7500_0000_0000;
/// Bridge request doorbell bits: 0 = a fresh request is posted, 1 = the
/// requester consumed the current reply chunk (streaming ack).
const VFS_MBX_REQ_POSTED: u64 = 1;
const VFS_MBX_REQ_ACKED: u64 = 2;

// 27.5 stage bits — mirrored verbatim by the driver's svc leg
// (crates/virtio-blk-driver/src/main.rs, storage-d1 domain arm).
// BLK_LIVE is consumed by the choreo thread to pace the vfs_server
// spawn; LEGS_DONE/DEATH_OK/CONTINUITY_OK frame the teardown window.
const SVC_D2I_BLK_LIVE: u64 = 1 << 0;
const SVC_D2I_LEGS_DONE: u64 = 1 << 1;
const SVC_D2I_DEATH_OK: u64 = 1 << 2;
const SVC_D2I_CONTINUITY_OK: u64 = 1 << 3;
const SVC_I2D_REVOKED: u64 = 1 << 0;
const SVC_I2D_RECLAIMED: u64 = 1 << 1;
/// Pacing release for the driver's vfs leg — signaled after the staged
/// vfs_server spawn + `vfs` publication poll completes.
const SVC_I2D_VFS_UP: u64 = 1 << 2;

/// Staged `vfs_server.elf` (ptr,len) — recorded by init's main loop
/// before the domain spawns start; consumed once by the service
/// choreo at BLK_LIVE. (0,0) = absent.
static mut VFS_STAGE: (u64, u64) = (0, 0);

pub fn stage_vfs_elf(data: &[u8]) {
    unsafe {
        VFS_STAGE = (data.as_ptr() as u64, data.len() as u64);
    }
}

/// QEMU isa-serial ports the choreography programs (THR=0x3e8 unused
/// for data — only the IER edge matters).
const TCG_UART_IER: u16 = 0x3E9;

// Stage bits — mirrored verbatim by tcg_driver/src/main.rs.
const TCG_D2I_ARMED: u64 = 1 << 0;
const TCG_D2I_PHASE_DONE: u64 = 1 << 1;
const TCG_D2I_DEATH_OK: u64 = 1 << 2;
const TCG_D2I_GEN2_ARMED: u64 = 1 << 3;
const TCG_I2D_REVOKED: u64 = 1 << 0;
const TCG_I2D_RECLAIMED: u64 = 1 << 1;

unsafe fn outb(port: u16, value: u8) {
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}

/// One rising edge on the UART's IRQ output: drop IER, then enable the
/// THR-empty interrupt — pending since reset, so GSI 11 asserts.
fn uart_irq11_pulse() {
    unsafe {
        outb(TCG_UART_IER, 0x00);
        outb(TCG_UART_IER, 0x02);
    }
}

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

fn choreo_idle() -> ! {
    loop {
        yield_now();
    }
}

/// 27.5: the pacer body — a yield loop plus a sparse heartbeat so the
/// log can tell "kernel alive, threads blocked" from "kernel dead".
/// ~2^24 yields lands a marker every few seconds under TCG.
fn svc_pacer_thread() -> ! {
    let mut n: u64 = 0;
    loop {
        yield_now();
        n = n.wrapping_add(1);
        if n.trailing_zeros() >= 19 {
            print("[init-svc] pacer alive\n");
        }
    }
}

/// 27.5: endpoint IPC helpers for the vfs bridge — plain unarmed
/// SYS_SEND/SYS_RECV on init's proven channel (armed deadlines never
/// lapse late-boot; these must not be armed).
fn init_send_words(ep: u64, words: &[u64; 8]) -> u64 {
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") 1u64 => ret, // SYS_SEND
            in("rdi") ep,
            in("rsi") words[0],
            in("rdx") 0u64,
            inout("r10") 7u64 => _, // extra words: words[1..8]
            inout("r8") words.as_ptr().add(1) as u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r15") 0u64 => _,
            out("r13") _,    // kernel zeroes r13 on IPC delivery
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

fn init_send_cap(ep: u64, word: u64, cap_slot: u64) -> u64 {
    let cptrs = [cap_slot];
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") 1u64 => ret, // SYS_SEND
            in("rdi") ep,
            in("rsi") word,
            in("rdx") 0u64,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 1u64 => _,
            inout("r12") cptrs.as_ptr() as u64 => _,
            inout("r15") 0u64 => _,
            out("r13") _,    // kernel zeroes r13 on IPC delivery
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// SYS_RECV landing the message in `out` (sender_tid, label, length,
/// badge, words[0..8] at out[4..12], caps_count, cap_slots). Unarmed —
/// blocks until delivery.
/// 27.5: one unarmed `SYS_CALL` of an 8-word message — the bridge's
/// provider-facing transport. The reply-bound wire carries word0 only
/// (the proven-reliable init↔registry shape; endpoint-queue replies
/// decay late-boot).
fn init_call(ep: u64, words: &[u64; 8]) -> u64 {
    let mut out = libveridian::types::RecvOutput::new();
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_CALL => ret,
            in("rdi") ep,
            in("rsi") words[0],
            inout("rdx") 0u64 => _,
            inout("r10") 7u64 => _,
            inout("r8") words[1..].as_ptr() as u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") &mut out as *mut libveridian::types::RecvOutput as u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

fn init_recv_out(ep: u64, out: &mut [u64; 16]) -> u64 {
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") 2u64 => ret, // SYS_RECV
            inout("rdi") ep => _,
            inout("rsi") 0u64 => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") out.as_mut_ptr() as u64 => _,
            inout("r15") 0u64 => _,
            out("r13") _,    // kernel zeroes r13 on IPC delivery
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// 27.5: the vfs↔provider mailbox bridge — vfs posts D3 ops into the
/// shared frame's request half (8 words at offset 0) and rings the
/// REQ doorbell; this thread forwards each op onto the provider's
/// phase-B door endpoint (arg0 = the spec's `endpoint_slot`, the same
/// endpoint object registered as `blk`), collects replies on its own
/// endpoint, writes the reply words at offset 64, and rings RSP.
/// CHUNK streams are paced one-per-ack via the REQ doorbell's ACKED
/// bit. Spawn_agent children can't drive endpoint IPC reliably under
/// the P27 kernel (dbg4..7: armed waits never lapse, queued sends
/// decay); init's channel is the proven one.
fn svc_vfs_bridge_thread() -> ! {
    let door = thread_arg0();
    if crate::runtime::frame_map(
        VFS_MBX_FRAME_SLOT,
        VFS_MBX_INIT_VADDR,
        veridian_shared::syscall_abi::FRAME_MAP_WRITE,
    ) == u64::MAX
    {
        print("[init-svc] vfs bridge: mailbox map failed\n");
        choreo_idle();
    }
    print("[init-svc] vfs bridge up\n");
    let req_mbx = VFS_MBX_INIT_VADDR as *const u64;
    let rsp_mbx = (VFS_MBX_INIT_VADDR + 64) as *mut u64;
    loop {
        let got = sys_wait(VFS_MBX_REQ_NOTIF);
        if got == u64::MAX {
            choreo_idle();
        }
        if got & VFS_MBX_REQ_POSTED == 0 {
            continue;
        }
        let mut req = [0u64; 8];
        unsafe {
            for i in 0..8 {
                req[i] = core::ptr::read_volatile(req_mbx.add(i));
            }
        }
        if req[0] == veridian_shared::d3_contract::D3_OP_LOAD_RANGE {
            // Reply-bound stream: the door answers CHUNK, then each
            // NEXT call pulls one u64 of the staged range; pack the
            // mailbox's CHUNK replies and keep the DONE terminator.
            let first = init_call(door, &req);
            if first != veridian_shared::d3_contract::D3_OP_CHUNK {
                unsafe {
                    core::ptr::write_volatile(rsp_mbx, first);
                }
                let _ = sys_signal(VFS_MBX_RSP_NOTIF, 1);
                continue;
            }
            let total_bytes = req[2] as usize * 512;
            let mut off = 0usize;
            while off < total_bytes {
                let mut rsp = [0u64; 8];
                rsp[0] = veridian_shared::d3_contract::D3_OP_CHUNK;
                rsp[1] = off as u64;
                for i in 0..6 {
                    if off + i * 8 < total_bytes {
                        rsp[2 + i] = init_call(
                            door,
                            &[veridian_shared::d3_contract::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0],
                        );
                    }
                }
                unsafe {
                    for i in 0..8 {
                        core::ptr::write_volatile(rsp_mbx.add(i), rsp[i]);
                    }
                }
                let _ = sys_signal(VFS_MBX_RSP_NOTIF, 1);
                loop {
                    let ack = sys_wait(VFS_MBX_REQ_NOTIF);
                    if ack == u64::MAX {
                        choreo_idle();
                    }
                    if ack & VFS_MBX_REQ_ACKED != 0 {
                        break;
                    }
                }
                off += veridian_shared::d3_contract::D3_CHUNK_BYTES;
            }
            unsafe {
                core::ptr::write_volatile(rsp_mbx, veridian_shared::d3_contract::D3_OP_DONE);
            }
            let _ = sys_signal(VFS_MBX_RSP_NOTIF, 1);
            continue;
        }
        // Single-word replies: HELLO→ACK, STORE_CHUNK→ACK,
        // STORE_RANGE→DONE/ERR, unknown→ERR.
        let reply = init_call(door, &req);
        unsafe {
            core::ptr::write_volatile(rsp_mbx, reply);
        }
        let _ = sys_signal(VFS_MBX_RSP_NOTIF, 1);
    }
}

/// 27.5: one `OP_LOOKUP` on the initramfs registry endpoint — the
/// service-publication poll the service choreo uses to pace the
/// driver's vfs leg. Returns true on a found reply (status 0 with a
/// cap attached). The deposited endpoint copy lands in init's root —
/// a dead cap is harmless here.
fn registry_lookup_hit(name: &libveridian::ipc::ServiceName) -> bool {
    let words = name.into_words();
    let mut out = libveridian::types::RecvOutput::new();
    let word0: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_CALL => word0,
            in("rdi") CPTR_REGISTRY_ENDPOINT,
            in("rsi") 2u64, // OP_LOOKUP (libveridian::ipc)
            inout("rdx") 0u64 => _,
            inout("r10") 4u64 => _, // extra words: the 4-word service name
            inout("r8") words.as_ptr() as u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") &mut out as *mut libveridian::types::RecvOutput as u64 => _,
            // Never arm an IPC deadline on the choreo thread: an armed
            // deadline leaves a stale TimerEvent that the expired-drain
            // can attach to a LATER IPC block on this thread (a false
            // timeout + orphaned endpoint entry — the same hazard the
            // driver evidence path avoids with r15=0 everywhere).
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    word0 == 0 && out.extra_caps_count > 0
}

/// 27.5: one `OP_REGISTER` carrying an endpoint cap — the init-proxied
/// `vfs` publication (the spawn_agent child's own SYS_CALL wedges on
/// reply delivery under the P27 kernel, so the choreo registers on its
/// behalf through the proven init channel). Returns true on status 0.
fn registry_register_cap(name: &libveridian::ipc::ServiceName, cap_slot: u64) -> bool {
    let words = name.into_words();
    let cptrs = [cap_slot];
    let mut out = libveridian::types::RecvOutput::new();
    let word0: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_CALL => word0,
            in("rdi") CPTR_REGISTRY_ENDPOINT,
            in("rsi") 1u64, // OP_REGISTER (libveridian::ipc)
            inout("rdx") 0u64 => _,
            inout("r10") 4u64 => _,
            inout("r8") words.as_ptr() as u64 => _,
            inout("r9") 1u64 => _,
            inout("r12") cptrs.as_ptr() as u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") &mut out as *mut libveridian::types::RecvOutput as u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    word0 == 0 && out.words[0] == 0
}

/// Choreography thread body — `arg0` is a `*const DriverDomainSpec`
/// naming the spawned tcg_driver domain (the table entry is 'static).
fn tcg_choreo_thread() -> ! {
    let spec = unsafe { &*(thread_arg0() as *const DriverDomainSpec) };
    let Some(sync) = spec.sync else {
        print("[init-tcg] choreo on a sync-less spec; idle\n");
        choreo_idle();
    };
    let Some(req) = spec.requests.first() else {
        choreo_idle();
    };
    print("[init-tcg] choreo up\n");

    // Gen-1: driver bound + armed the line — fire it (real IOAPIC
    // edge through the QEMU isa-serial at 0x3e8/irq=11).
    let mut seen: u64 = 0;
    loop {
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
        if seen & TCG_D2I_ARMED != 0 {
            break;
        }
    }
    uart_irq11_pulse();
    print("[init-tcg] irq fired gen=1\n");

    // Driver finished its gen-1 exercises → anchor-revoke → cap-death.
    loop {
        if seen & TCG_D2I_PHASE_DONE != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    let _ = cnode_revoke(spec.anchor_base);
    print("[init-tcg] anchor revoked\n");
    sys_signal(sync.init_i2d_slot, TCG_I2D_REVOKED);

    // Driver confirmed death across the whole window → fresh re-claim
    // (same target/window, fresh anchor slot — the revoked anchor cap
    // still occupies anchor_base), then report the new generation on
    // the I2D channel (bits 8.. carry it).
    loop {
        if seen & TCG_D2I_DEATH_OK != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    let reclaim_anchor = spec.anchor_base + spec.requests.len() as u64;
    let packed = libveridian::syscalls::device_claim_target(
        req.namespace as u64,
        req.record_id,
    );
    match libveridian::syscalls::device_claim(
        packed,
        spec.cnode_slot,
        req.base_slot as u64,
        req.access as u64,
        reclaim_anchor,
    ) {
        Ok(gen2) => {
            print("[init-tcg] re-claim gen=");
            tcg_print_u64(gen2 as u64);
            print("\n");
            sys_signal(sync.init_i2d_slot, TCG_I2D_RECLAIMED | ((gen2 as u64) << 8));
        }
        Err(_) => {
            print("[init-tcg] re-claim FAILED\n");
            choreo_idle();
        }
    }

    // Gen-2: driver verified the fresh caps and re-armed — fire again.
    loop {
        if seen & TCG_D2I_GEN2_ARMED != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    uart_irq11_pulse();
    print("[init-tcg] irq fired gen=2\n");
    print("[init-tcg] choreography complete\n");
    choreo_idle();
}

// ── Phase 27.5 service-domain choreography (DQ-27-6) ────────────────
//
// The `blk` service domain carries the same DomainSyncNotifs channel
// shape as the tcg spec but no IRQ fixture — the leg under evidence is
// claim teardown *while the service is live*: revoke the broker-facing
// anchor after the full service chain is up (provider thread serving,
// `blk` + `vfs` registered, vfs client leg PASSed), let the provider
// observe dead caps, re-claim at a fresh generation, and confirm
// service continuity resumes. The thread also paces the staged
// vfs_server's spawn on BLK_LIVE — its `blk` lookup is bounded (256
// tries), far shorter than the domain's evidence legs, so an early
// spawn would race the publication and fail the mount.

/// Choreography thread body — `arg0` is a `*const DriverDomainSpec`
/// naming the spawned service domain (the table entry is 'static).
fn svc_revoke_choreo_thread() -> ! {
    let spec = unsafe { &*(thread_arg0() as *const DriverDomainSpec) };
    let Some(sync) = spec.sync else {
        print("[init-svc] choreo on a sync-less spec; idle\n");
        choreo_idle();
    };
    let Some(req) = spec.requests.first() else {
        choreo_idle();
    };
    print("[init-svc] choreo up\n");

    // `blk` is registered → the staged vfs_server (if any) may boot —
    // it finds the name on its first lookup, mounts THROUGH the
    // provider, and registers `vfs` for the driver's client leg.
    let mut seen: u64 = 0;
    loop {
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
        if seen & SVC_D2I_BLK_LIVE != 0 {
            break;
        }
    }
    let (vfs_ptr, vfs_len) = unsafe { VFS_STAGE };
    if vfs_len != 0 {
        print("[init-svc] blk live — spawning vfs_server.elf (paced)\n");
        // BLK_LIVE is sent post-registration, so `blk` is published —
        // and a reply-side cap deposit into an init thread dies on the
        // CDT transfer budget anyway (dbg6). Hand the child the spec's
        // door endpoint instead: init-root `endpoint_slot` is the same
        // endpoint object the driver registered as `blk`. `vfs`
        // publication below stays init-proxied (a spawn_agent child's
        // SYS_CALL wedges on reply delivery under the P27 kernel).
        let door_slot = spec
            .service
            .as_ref()
            .map(|svc| svc.endpoint_slot)
            .unwrap_or(u64::MAX);
        if door_slot == u64::MAX {
            print("[init-svc] no service door slot — vfs leg skipped\n");
        } else {
            let vfs_data = unsafe {
                core::slice::from_raw_parts(vfs_ptr as *const u8, vfs_len as usize)
            };
            spawn_agent(vfs_data, AgentKind::VfsServer, None, 3);
            // The bridge thread forwards the child's mailbox ops onto
            // the door endpoint (arg0 = init-root door cap slot).
            if retype_tcb(SVC_VFS_BRIDGE_TCB) == u64::MAX
                || tcb_create(SVC_VFS_BRIDGE_TCB, door_slot) == u64::MAX
                || tcb_configure(
                    SVC_VFS_BRIDGE_TCB,
                    svc_vfs_bridge_thread as *const () as u64,
                    0,
                    0,
                    0,
                ) == u64::MAX
                || tcb_start(SVC_VFS_BRIDGE_TCB) == u64::MAX
            {
                print("[init-svc] vfs bridge thread provisioning failed\n");
            }
            // The server signals its mounted doorbell when its mount +
            // HELLO leg is done; publish `vfs` (its self endpoint)
            // through the init-proxied register so the driver's client
            // leg still discovers the service by name.
            let mut mounted = false;
            for _ in 0..400_000 {
                let got = sys_wait(VFS_READY_NOTIF_SLOT);
                if got == u64::MAX {
                    yield_now();
                    continue;
                }
                if got & 1 != 0 {
                    mounted = true;
                    break;
                }
            }
            if !mounted {
                print("[init-svc] vfs ready notif not observed before bound\n");
            }
            let vfs_name = libveridian::ipc::ServiceName::from_str("vfs");
            if registry_register_cap(&vfs_name, 330) {
                print("[init-svc] vfs registered\n");
            } else {
                print("[init-svc] vfs registration failed\n");
            }
        }
    }
    sys_signal(sync.init_i2d_slot, SVC_I2D_VFS_UP);

    // The whole pre-revoke chain is declared live (own-door session,
    // `blk`+`vfs` registered, client read+write legs) → tear the claim.
    loop {
        if seen & SVC_D2I_LEGS_DONE != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    let _ = cnode_revoke(spec.anchor_base);
    print("[init-svc] anchor revoked\n");
    // The evidence DmaDomain under the claim can't free while non-
    // Quiesced — it parks in pending_reclaim; drain_pending_reclaim
    // runs at the top of the next SYS_CNODE_REVOKE, so a no-op revoke
    // here clears the claim's RevokeIndeterminate before re-claim.
    let _ = cnode_revoke(SVC_DRAIN_SLOT);
    sys_signal(sync.init_i2d_slot, SVC_I2D_REVOKED);

    loop {
        if seen & SVC_D2I_DEATH_OK != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    // Re-claim at a fresh generation — same request target/window, the
    // next anchor slot (anchor_base is still occupied by the revoked
    // anchor's tombstone). Bounded retry: each attempt drains
    // pending_reclaim first, so a still-Indeterminate claim resolves
    // instead of failing the leg outright.
    let reclaim_anchor = spec.anchor_base + spec.requests.len() as u64;
    let packed = libveridian::syscalls::device_claim_target(
        req.namespace as u64,
        req.record_id,
    );
    let mut reclaimed: Option<u32> = None;
    for _ in 0..64 {
        match libveridian::syscalls::device_claim(
            packed,
            spec.cnode_slot,
            req.base_slot as u64,
            req.access as u64,
            reclaim_anchor,
        ) {
            Ok(gen2) => {
                reclaimed = Some(gen2);
                break;
            }
            Err(_) => {
                let _ = cnode_revoke(SVC_DRAIN_SLOT);
                yield_now();
            }
        }
    }
    match reclaimed {
        Some(gen2) => {
            print("[init-svc] re-claim gen=");
            tcg_print_u64(gen2 as u64);
            print("\n");
            sys_signal(
                sync.init_i2d_slot,
                SVC_I2D_RECLAIMED | ((gen2 as u64) << 8),
            );
        }
        None => {
            print("[init-svc] re-claim FAILED\n");
            choreo_idle();
        }
    }

    loop {
        if seen & SVC_D2I_CONTINUITY_OK != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    print("[init-svc] service continuity confirmed; choreography complete\n");
    choreo_idle();
}

/// Start the post-spawn choreography for a domain. Caller: the
/// `DRIVER_DOMAINS` loop after `spawn_driver_domain` returns `true`.
/// No-op for specs without a sync channel (`spec.sync == None`).
pub fn start_domain_choreo(spec: &DriverDomainSpec) {
    let Some(_sync) = spec.sync else {
        return;
    };
    // 27.5: a service-carrying spec runs the revoke-under-service
    // choreography — no UART fixture, its own TCB slot.
    if spec.service.is_some() {
        // Pacer first — the svc path's armed IPC waits are only as
        // live as the timer pipeline, and the timer dies the moment
        // every runnable thread is blocked.
        if retype_tcb(SVC_PACER_TCB) == u64::MAX
            || tcb_create(SVC_PACER_TCB, 0) == u64::MAX
            || tcb_configure(SVC_PACER_TCB, svc_pacer_thread as *const () as u64, 0, 0, 0)
                == u64::MAX
            || tcb_start(SVC_PACER_TCB) == u64::MAX
        {
            print("[init-svc] pacer thread provisioning failed\n");
        }
        if retype_tcb(SVC_CHOREO_TCB) == u64::MAX
            || tcb_create(SVC_CHOREO_TCB, spec as *const DriverDomainSpec as u64) == u64::MAX
            || tcb_configure(
                SVC_CHOREO_TCB,
                svc_revoke_choreo_thread as *const () as u64,
                0,
                0,
                0,
            ) == u64::MAX
            || tcb_start(SVC_CHOREO_TCB) == u64::MAX
        {
            print("[init-svc] choreo thread provisioning failed\n");
            return;
        }
        print("[init-svc] choreo thread started\n");
        return;
    }
    // Mint the UART port range (0x3e8–0x3e9) onto the choreo TCB.
    let badge = (TCG_UART_IER - 1) as u64 | ((TCG_UART_IER as u64) << 16);
    if cnode_mint(
        CSPACE_IOPORT_SLOT,
        CSPACE_SELF_SLOT,
        TCG_UART_IOPORT,
        CAP_RIGHT_READ | CAP_RIGHT_WRITE,
        badge,
    ) == u64::MAX
    {
        print("[init-tcg] UART ioport mint failed\n");
        return;
    }
    if retype_tcb(TCG_CHOREO_TCB) == u64::MAX
        || tcb_create(TCG_CHOREO_TCB, spec as *const DriverDomainSpec as u64) == u64::MAX
        || tcb_configure(
            TCG_CHOREO_TCB,
            tcg_choreo_thread as *const () as u64,
            0,
            0,
            0,
        ) == u64::MAX
        || unsafe { syscall(SYS_IOPORT_ENABLE, TCG_CHOREO_TCB, TCG_UART_IOPORT, 0, 0, 0) }
            == u64::MAX
        || tcb_start(TCG_CHOREO_TCB) == u64::MAX
    {
        print("[init-tcg] choreo thread provisioning failed\n");
        return;
    }
    print("[init-tcg] choreo thread started\n");
}
