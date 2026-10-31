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
pub(crate) const USER_SPACE_LIMIT: u64 = 0x0000_8000_0000_0000;

/// Init's own-VSpace scratch window: a single 4 KiB page used to stage
/// each child frame before it is mapped into the child's VSpace.
const SCRATCH_VADDR: u64 = 0x7000_0000_0000;

/// ELF, scratch and stack pages use the dedicated frame untyped. Keep the
/// bootstrap untyped available for CNodes, TCBs and the grant tanks.
fn retype_loader_frame(dest_cptr: u64) -> u64 {
    retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, dest_cptr)
}

/// Map every validated `PT_LOAD` segment of `image` into `vspace_phys`,
/// staging bytes through the scratch window. `frame_slot` is the running
/// root-CNode frame-cursor; it is advanced once per mapped page. `guard`
/// is the spawn rollback journal: `frame_retyped` runs the instant each
/// retype succeeds — BEFORE the map calls that may still fail — so a
/// mid-loop error never leaves a retyped frame outside the revoke window.
///
/// All bounds were validated by `elfplan::ElfImage::parse`, so the only
/// failure modes here are resource failures (retype/map syscalls).
///
/// `pub(crate)` for `exec.rs` — the `run <prog>` path consumes the same
/// staging loop with a caller-managed frame-slot window.
///
/// `scratch_vaddr` selects the caller-private staging page in *init's*
/// VSpace. Two runtime spawners live in that VSpace: the boot-time
/// spawn path (`SCRATCH_VADDR`) and the exec service thread
/// (`exec::EXEC_SCRATCH_VADDR`). Sharing one VA would let a concurrent
/// `run` clobber an in-flight staging page of the other spawner, so the
/// window is a parameter rather than the module constant.
pub(crate) fn map_elf_image(
    image: &elfplan::ElfImage<'_>,
    vspace_phys: u64,
    frame_slot: &mut u64,
    guard: &mut SpawnGuard,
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
            if retype_agent_image_frame(*frame_slot) == u64::MAX {
                return Err("failed to allocate ELF frame");
            }
            guard.frame_retyped(*frame_slot);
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

/// LANE-09 (bootstrap-untyped exhaustion fix): dedicated 4 MiB untypeds the
/// loader carves agent ELF `PT_LOAD` pages, main stacks, scratch frames,
/// and the safetensors mapping from. Previously every one of those frames
/// was charged to the single 4 MiB bootstrap untyped (`CPTR_BOOTSTRAP_UNTYPED`),
/// which also feeds all endpoints/TCBs/CNodes and the whole init-tx
/// validation gauntlet: registry+llm+vision images alone are ~912 pages, so
/// the watermark reached exactly 4 MiB inside `validate_multi_process`
/// (`[init-tx] echo rodata frame retype failed`, untyped source=1 free=0).
///
/// The pool is bump-accounted like the grant pool: `AGENT_IMG_ALLOCATED_PAGES`
/// selects the source (`allocated / AGENT_IMG_SOURCE_PAGES`) and advances
/// only after the consuming retype succeeds. There is no failure latch and
/// no grant-slot recycling hazard — each frame lands at a distinct,
/// per-agent CNode window slot — but pages consumed by a failed spawn stay
/// consumed (the untyped watermark is monotonic), so a spawn's whole image
/// demand is probed once up front to fail fast instead of iterating a
/// PT_LOAD range worth of doomed retypes (that per-page failure walk is
/// what pushed the vision_agent marker past the QEMU bound — see
/// tools/ci-boot-smoke.ps1).
const AGENT_IMG_SOURCE_PAGES: usize = 1024; // one 4 MiB source = 1024 x 4 KiB
const AGENT_IMG_TOTAL_PAGES: usize =
    AGENT_IMG_SOURCE_PAGES * veridian_shared::syscall_abi::AGENT_IMAGE_UNTYPED_SLOTS.len();
static AGENT_IMG_ALLOCATED_PAGES: AtomicUsize = AtomicUsize::new(0);

fn check_agent_image_budget(pages: usize) -> Result<(), &'static str> {
    let allocated = AGENT_IMG_ALLOCATED_PAGES.load(Ordering::Relaxed);
    if pages > AGENT_IMG_TOTAL_PAGES.saturating_sub(allocated) {
        print("[loader] AGENT-IMG CEILING: image untyped pool exhausted\n");
        return Err("insufficient agent-image pages");
    }
    Ok(())
}

/// Retype one 4 KiB agent-image frame into `dest_slot` from whichever
/// image-pool untyped the cursor currently names. The cursor crosses a
/// source boundary on the exact page the previous source fills; the
/// counter advances only after the retype succeeds, so a failed retype
/// never desynchronises the accounting.
fn retype_agent_image_frame(dest_slot: u64) -> u64 {
    let allocated = AGENT_IMG_ALLOCATED_PAGES.load(Ordering::Relaxed);
    let src_idx = allocated / AGENT_IMG_SOURCE_PAGES;
    // LANE-09 ceiling audit: same fail-closed guard as the grant pool —
    // init's panic handler is a silent `loop {}`, so an out-of-range
    // cursor must emit a marker and fail the call, never panic-index.
    if src_idx >= veridian_shared::syscall_abi::AGENT_IMAGE_UNTYPED_SLOTS.len() {
        print("[loader] AGENT-IMG CEILING: pool source cursor out of range\n");
        return u64::MAX;
    }
    if crate::runtime::retype_frame_4k_from_into(
        veridian_shared::syscall_abi::AGENT_IMAGE_UNTYPED_SLOTS[src_idx],
        dest_slot,
    ) == u64::MAX
    {
        return u64::MAX;
    }
    AGENT_IMG_ALLOCATED_PAGES.store(allocated + 1, Ordering::Relaxed);
    dest_slot
}

// ─── LANE-09 (spawn OOM/exhaustion audit): mid-spawn rollback ────────────
//
// Before this journal every error return after `vspace_create` leaked the
// whole allocation prefix: the VSpace, the TCB/CNode/endpoint caps, the
// scratch frame, every ELF/stack/safetensors frame retyped so far, and a
/// bound thread once `tcb_create` landed. `SpawnGuard` records each
/// root-CNode slot the spawn populates; `Drop` before `commit()` hands
/// them all back through `SYS_CNODE_REVOKE`.
///
/// Phase-19 revoke semantics make this sufficient: revoke invalidates the
/// cap's whole CDT subtree (the mints staged inside the child CSpace die
/// with their parents), sweeps the dead caps out of every CNode, and
/// reclaims the object unmap-then-free — including scratch-window
/// mappings a failed `frame_unmap` left behind and the child-VSpace PTEs.
///
/// Revoke ordering is load-bearing:
///   1. `tcb_delete` first — a bound thread pins the child CNode as its
///      `cspace_root` (`reclaim_pins` -> `CspaceRoot`), so the CNode
///      object cannot be freed until the thread is gone.
///   2. The child CNode BEFORE the object slots — while that CNode lives,
///      the mints inside it keep the TCB/endpoint/frame objects
///      referenced, and a revoke would retain them
///      (`SYS_ERR_RECLAIM_RETAINED`) instead of freeing them.
///
/// Documented residuals (bounded, by design — see
/// docs/lane09-spawn-oom-audit.md):
///   * the doomed VSpace — `SYS_VSPACE_CREATE` registers under the
///     caller's CSpace and there is no destroy syscall; bounded by
///     `MAX_VSPACES_PER_OWNER` (=16) then create fails closed;
///   * the TCB registry object — `PinReason::SchedulerManaged`; the cap
///     and thread are reclaimed, the slot is retained (256-slot bound);
///   * agent-memory pages already banked into the shared grant tanks —
///     tank slots are unreachable by root-slot revoke and the
///     `AGENT_MEM_FAILED` latch already refuses retry;
///   * consumed image-pool pages — the pool watermark is monotonic;
///   * untyped watermarks themselves — carved memory returns only on a
///     whole-untyped revoke (the pools are never revoked);
///   * the virtio handoff latch (`mark_handed_off` mint-once) — a driver
///     spawn failing after `virtio_bind` cannot rebind the device.
const MAX_GUARDED_SLOTS: usize = 6;

struct SpawnGuard {
    /// Root-CNode slot of the child TCB cap (`u64::MAX` = not retyped).
    tcb_slot: u64,
    /// `tcb_create` bound the object to a thread — delete before revoke.
    tcb_bound: bool,
    /// `tcb_start` ran — suspend before delete (unreachable on today's
    /// error paths, kept for robustness if a later stage is added).
    tcb_started: bool,
    /// Root-CNode slot of the child CNode cap (`u64::MAX` = not retyped).
    cnode_slot: u64,
    /// Individually tracked object slots (endpoints, scratch frame,
    /// provider TCB) — each revoked iff recorded.
    extra: [u64; MAX_GUARDED_SLOTS],
    extra_len: usize,
    /// Frame window: `[frame_base, frame_hi)`. `frame_hi` advances to one
    /// past each slot the instant its retype succeeds.
    frame_base: u64,
    frame_hi: u64,
    /// LLM worker windows: `worker_tcb_base..+worker_tcb_count`,
    /// `worker_notif_base..+worker_notif_count` (counts are successful
    /// retypes, so a mid-loop failure revokes exactly the prefix).
    worker_tcb_base: u64,
    worker_tcb_count: u64,
    worker_notif_base: u64,
    worker_notif_count: u64,
    /// Set once the doomed VSpace was created — reported (not reclaimed)
    /// in the rollback marker as the documented residual.
    vspace_created: bool,
    committed: bool,
}

impl SpawnGuard {
    fn new() -> Self {
        SpawnGuard {
            tcb_slot: u64::MAX,
            tcb_bound: false,
            tcb_started: false,
            cnode_slot: u64::MAX,
            extra: [0; MAX_GUARDED_SLOTS],
            extra_len: 0,
            frame_base: u64::MAX,
            frame_hi: 0,
            worker_tcb_base: 0,
            worker_tcb_count: 0,
            worker_notif_base: 0,
            worker_notif_count: 0,
            vspace_created: false,
            committed: false,
        }
    }

    /// Record one object slot (endpoint / scratch frame / provider TCB).
    /// A full table cannot strand the cap silently — the slot is left
    /// untracked and the failure marker below counts it; in practice the
    /// table is sized for the largest spawn (virtio driver: 3).
    fn track(&mut self, slot: u64) {
        if self.extra_len < MAX_GUARDED_SLOTS {
            self.extra[self.extra_len] = slot;
            self.extra_len += 1;
        }
    }

    /// Mark `slot`'s frame retype as consumed — call BEFORE the map calls
    /// that may still fail, so the frame stays inside the revoke window.
    fn frame_retyped(&mut self, slot: u64) {
        if self.frame_base == u64::MAX {
            self.frame_base = slot;
        }
        self.frame_hi = slot + 1;
    }

    fn commit(&mut self) {
        self.committed = true;
    }
}

impl Drop for SpawnGuard {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        let allocated = (self.tcb_slot != u64::MAX)
            || (self.cnode_slot != u64::MAX)
            || self.extra_len > 0
            || self.frame_base != u64::MAX
            || self.worker_tcb_count > 0
            || self.worker_notif_count > 0;
        if !allocated && !self.vspace_created {
            return;
        }

        // 1. A bound thread pins the child CNode (`CspaceRoot`) — delete
        //    it first. `SYS_TCB_DELETE` needs a bound TCB; errors are
        //    non-fatal (the subsequent revokes still reclaim the rest).
        if self.tcb_started {
            let _ = tcb_suspend(self.tcb_slot);
        }
        if self.tcb_bound {
            let _ = tcb_delete(self.tcb_slot);
        }

        let mut revoked = 0u64;
        let mut retained = 0u64;
        let mut failed = 0u64;
        let mut revoke = |slot: u64| {
            let r = cnode_revoke(slot);
            if r == 0 {
                revoked += 1;
            } else if r == u64::MAX {
                failed += 1;
            } else {
                // SYS_ERR_RECLAIM_RETAINED — authority is gone; the object
                // queues for the deferred orphan drain.
                retained += 1;
            }
        };

        // 2. The child CNode first — while it lives, the staged mints keep
        //    the objects below referenced and their revokes would retain.
        if self.cnode_slot != u64::MAX {
            revoke(self.cnode_slot);
        }
        // 3. Object slots (endpoints, scratch frame, provider objects).
        for i in 0..self.extra_len {
            revoke(self.extra[i]);
        }
        // 4. The TCB cap — the object itself is scheduler-pinned
        //    (residual); the cap and its child mints die here.
        if self.tcb_slot != u64::MAX {
            revoke(self.tcb_slot);
        }
        // 5. LLM worker windows — counts are successful retypes only.
        for w in 0..self.worker_tcb_count {
            revoke(self.worker_tcb_base + w);
        }
        for w in 0..self.worker_notif_count {
            revoke(self.worker_notif_base + w);
        }
        // 6. The frame window — every slot a retype reached, mapped or not.
        if self.frame_base != u64::MAX {
            for slot in self.frame_base..self.frame_hi {
                revoke(slot);
            }
        }

        print("[loader] spawn rollback: revoked=");
        crate::print_u64(revoked);
        print(" retained=");
        crate::print_u64(retained);
        print(" failed=");
        crate::print_u64(failed);
        if self.vspace_created {
            print(" vspace-leaked=1");
        }
        print("\n");
    }
}

pub fn spawn_virtio_driver(elf_data: &[u8]) -> Result<(), &'static str> {
    print("[loader] Spawning virtio-blk driver agent...\n");
    let cnode_slot = AGENT_CNODE_SLOT + VIRTIO_DRIVER_AGENT_IDX * 10;
    let tcb_slot = AGENT_TCB_SLOT + VIRTIO_DRIVER_AGENT_IDX * 10;
    let frame_alloc_start = VIRTIO_DRIVER_FRAME_BASE;
    // LANE-09: mid-spawn rollback journal — Drop revokes every recorded
    // slot if any stage below returns Err (see SpawnGuard).
    let mut guard = SpawnGuard::new();

    let image = elfplan::ElfImage::parse(elf_data, USER_SPACE_LIMIT)
        .map_err(|_| "invalid ELF")?;
    // LANE-09: image-pool preflight — probe the whole image+stack demand
    // before the first object so a budget-short spawn fails fast rather
    // than walking a PT_LOAD range of per-page retype failures.
    let image_pages: usize = image
        .load_segments()
        .map(|seg| seg.page_count() as usize)
        .sum();
    check_agent_image_budget(image_pages + 4 /* main stack */)?;

    let vspace_phys = vspace_create();
    if vspace_phys == u64::MAX {
        return Err("failed to create VSpace");
    }
    guard.vspace_created = true;

    if retype_tcb(tcb_slot) == u64::MAX {
        return Err("failed to allocate TCB");
    }
    guard.tcb_slot = tcb_slot;
    if retype_cnode_into(cnode_slot, 12) == u64::MAX {
        return Err("failed to allocate CNode");
    }
    guard.cnode_slot = cnode_slot;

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
    guard.track(provider_endpoint_slot);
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
    guard.track(provider_tcb_root_slot);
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
    // self endpoint — see ADR-0009's 10.6 addendum). GRANT is required: the
    // D3_VFS_HELLO transfers a copy of this endpoint to the server, and the
    // kernel rejects IPC transfer of caps minted without GRANT — the HELLO
    // would be dropped silently, leaving the server's replies undeliverable.
    let client_endpoint_slot = provider_endpoint_slot + 1;
    if crate::runtime::retype_endpoint(client_endpoint_slot) == u64::MAX {
        return Err("failed to allocate driver client endpoint");
    }
    guard.track(client_endpoint_slot);
    if cnode_mint(
        client_endpoint_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT,
        libveridian::types::CapRights::RW.0 | libveridian::types::CapRights::GRANT.0,
        0,
    ) == u64::MAX
    {
        return Err("failed to inject driver client endpoint");
    }

    let mut current_frame_slot = frame_alloc_start;
    map_elf_image(&image, vspace_phys, &mut current_frame_slot, &mut guard)?;

    // Stack
    let stack_pages = 4u64;
    let stack_top = 0x7FFF_FFFF_0000;
    let stack_start = stack_top - stack_pages * 4096;
    for p in 0..stack_pages {
        let page_vaddr = stack_start + p * 4096;
        if retype_agent_image_frame(current_frame_slot) == u64::MAX {
            return Err("failed to allocate stack frame");
        }
        guard.frame_retyped(current_frame_slot);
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
    guard.tcb_bound = true;
    if tcb_configure(tcb_slot, image.entry(), stack_top, vspace_phys, cnode_slot) == u64::MAX {
        return Err("failed to configure TCB");
    }
    if tcb_set_priority(tcb_slot, 128) == u64::MAX {
        return Err("failed to set TCB priority");
    }
    if tcb_start(tcb_slot) == u64::MAX {
        return Err("failed to start TCB");
    }
    guard.tcb_started = true;
    guard.commit();
    print("[loader] virtio-blk driver spawned successfully!\n");
    Ok(())
}

fn check_agent_memory_budget(pages: usize) -> Result<(), &'static str> {
    // Heap-exempt kinds (Registry, VfsServer) carry a zero-page request:
    // they hold no pool or tank claim, so a prior consumer's
    // mid-provision failure latch must not cascade-skip their spawn —
    // the retained-slot hazard the latch guards can never apply to a
    // request that touches nothing.
    if pages == 0 {
        return Ok(());
    }
    if AGENT_MEM_FAILED.load(Ordering::Relaxed) {
        return Err("agent-memory provisioning stopped after prior failure; resources retained");
    }
    // LANE-09 ceiling audit: each rejection below emits a distinct
    // AGENT-MEM CEILING marker so a resource-ceiling skip is greppably
    // different from a defect skip in the boot log.
    let allocated = AGENT_MEM_ALLOCATED_PAGES.load(Ordering::Relaxed);
    if pages > AGENT_MEM_TOTAL_PAGES.saturating_sub(allocated) {
        print("[loader] AGENT-MEM CEILING: untyped pool exhausted\n");
        return Err("insufficient agent-memory pages");
    }
    let banked = AGENT_MEM_TANK_NEXT.load(Ordering::Relaxed);
    if pages > AGENT_MEM_TANK_CAPACITY.saturating_sub(banked) {
        print("[loader] AGENT-MEM CEILING: grant tank capacity exceeded\n");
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
        // LANE-09 ceiling audit: check_agent_memory_budget bounds
        // allocated < AGENT_MEM_TOTAL_PAGES, so src_idx is always in
        // range — but init's panic handler is a silent `loop {}` (no
        // output), so an out-of-range cursor must fail closed with a
        // marker rather than panic-index the slot table.
        if src_idx >= veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.len() {
            print("[loader] AGENT-MEM CEILING: pool source cursor out of range\n");
            return Err("agent-memory pool source cursor out of range");
        }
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
        // LANE-09 ceiling audit: same fail-closed guard on the tank
        // cursor — indexing AGENT_MEM_TANK_SLOTS at tank_idx >=
        // CAPACITY (tank_idx / 4096 == 2) would panic, and init dies
        // silently on panic.
        if tank_idx >= AGENT_MEM_TANK_CAPACITY {
            print("[loader] AGENT-MEM CEILING: grant tank exhausted\n");
            return Err("agent-memory grant tank exhausted");
        }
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
    // LANE-09: mid-spawn rollback journal — Drop revokes every recorded
    // slot if any stage below returns Err (see SpawnGuard).
    let mut guard = SpawnGuard::new();

    let image = elfplan::ElfImage::parse(elf_data, USER_SPACE_LIMIT)
        .map_err(|_| "invalid ELF")?;
    if agent_kind == AgentKind::Llm
        && safetensors_data.filter(|data| !data.is_empty()).is_none()
    {
        return Err("missing LLM weights");
    }
    // LANE-09 (spawn-gate interaction): VfsServer is heap-exempt —
    // 8aabe1d's exemption was dropped in the 29dab76 rewrite. The crate
    // carries no allocator (every buffer is a static or stack frame), so
    // a VISION_HEAP_SIZE grant is dead weight AND the budget probe would
    // charge 512 pages the pool cannot spare on the full initramfs
    // (llm 4096+12 workers + vision 512 = 4620 used of 5120; 512 more
    // overflows), turning every vfs spawn into a guaranteed skip.
    let heap_size = match agent_kind {
        // VfsServer is grant-exempt (see the provisioning comment below):
        // accounting a heap it will never receive would only tighten the
        // budget check against pages nothing allocates.
        AgentKind::Registry | AgentKind::VfsServer => 0,
        AgentKind::Llm => libveridian::types::LLM_HEAP_SIZE,
        AgentKind::Vision => libveridian::types::VISION_HEAP_SIZE,
    };
    let worker_pages = if agent_kind == AgentKind::Llm {
        libveridian::types::LLM_WORKER_COUNT
            * (libveridian::types::LLM_WORKER_STACK_SIZE / 4096) as usize
    } else {
        0
    };
    check_agent_memory_budget((heap_size / 4096) as usize + worker_pages)?;

    // LANE-09: image-pool preflight — ELF PT_LOAD pages + scratch frame +
    // safetensors pages + 4-page main stack, probed once before any object
    // is created so a budget-short spawn fails fast (mirrors the
    // agent-memory preflight just above; both precede vspace_create).
    let image_pages: usize = image
        .load_segments()
        .map(|seg| seg.page_count() as usize)
        .sum();
    let st_pages = safetensors_data
        .map(|data| (data.len() + 0xFFF) / 4096)
        .unwrap_or(0);
    check_agent_image_budget(image_pages + 1 + st_pages + 4)?;

    let vspace_phys = vspace_create();
    if vspace_phys == u64::MAX {
        return Err("failed to create VSpace");
    }
    guard.vspace_created = true;

    if retype_tcb(tcb_slot) == u64::MAX {
        return Err("failed to allocate TCB");
    }
    guard.tcb_slot = tcb_slot;

    if retype_cnode_into(cnode_slot, 12) == u64::MAX {
        // 12-bit radix = 4096 slots
        return Err("failed to allocate CNode");
    }
    guard.cnode_slot = cnode_slot;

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
    guard.track(self_endpoint_slot);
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
    // The former 0xFFFF_FFFF "all bits" idiom is now rejected by
    // SYS_CNODE_MINT's unknown-bits check — RW|GRANT|REVOKE is the
    // precise set the comment describes (lanes 06+09+11 fixups).
    let scratch_frame_slot = 301 + agent_idx * 10;
    if retype_agent_image_frame(scratch_frame_slot) == u64::MAX {
        return Err("failed to allocate scratch frame");
    }
    guard.track(scratch_frame_slot);
    // Rights must spell the full CapRights mask, not all-bits: the
    // SYS_CNODE_MINT gate rejects any value with bits outside
    // CapRights::ALL (0x1F) fail-closed — 0xFFFF_FFFF previously relied on
    // the kernel masking down to ALL and now fails the rights validation,
    // skipping every agent spawn.
    if cnode_mint(
        scratch_frame_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SCRATCH_FRAME_SLOT,
        // SEC-15 strict decode: SYS_CNODE_MINT rejects rights outside
        // CapRights::ALL — the pre-gate all-ones wildcard minted
        // nothing and every spawn skipped on 'failed to inject scratch
        // frame'. RW|GRANT|REVOKE is the precise set the scratch frame
        // needs (EXECUTE excluded — least privilege, lane11 resolution).
        libveridian::types::CapRights::RW.0
            | libveridian::types::CapRights::GRANT.0
            | libveridian::types::CapRights::REVOKE.0,
        0,
    ) == u64::MAX
    {
        return Err("failed to inject scratch frame");
    }

    if agent_kind == AgentKind::Llm {
        let worker_tcb_root_base = 3500 + agent_idx * 32;
        let worker_notif_root_base = 3600 + agent_idx * 32;
        guard.worker_tcb_base = worker_tcb_root_base;
        guard.worker_notif_base = worker_notif_root_base;
        for worker in 0..libveridian::types::LLM_WORKER_COUNT as u64 {
            let root_tcb_slot = worker_tcb_root_base + worker;
            let child_tcb_slot = libveridian::types::CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT + worker;
            if retype_tcb(root_tcb_slot) == u64::MAX {
                return Err("failed to allocate LLM worker TCB");
            }
            guard.worker_tcb_count += 1;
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
            guard.worker_notif_count += 1;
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
        guard.worker_notif_count += 1;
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

    let mut current_frame_slot = if agent_kind == AgentKind::VfsServer {
        VFS_SERVER_FRAME_BASE
    } else {
        FRAME_ALLOC_START + agent_idx * 1000
    };
    map_elf_image(&image, vspace_phys, &mut current_frame_slot, &mut guard)?;

    if let Some(safetensors) = safetensors_data {
        let st_base = 0x6000_0000_0000u64;
        let st_pages = (safetensors.len() + 0xFFF) / 4096;
        for p in 0..st_pages {
            let page_vaddr = st_base + (p as u64) * 4096;

            if retype_agent_image_frame(current_frame_slot) == u64::MAX {
                return Err("failed to allocate frame for safetensors");
            }
            guard.frame_retyped(current_frame_slot);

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
        if retype_agent_image_frame(current_frame_slot) == u64::MAX {
            return Err("failed to allocate stack frame");
        }
        guard.frame_retyped(current_frame_slot);
        let flags = veridian_shared::syscall_abi::FRAME_MAP_WRITE;
        if vspace_map_frame(current_frame_slot, vspace_phys, page_vaddr, flags) == u64::MAX {
            return Err("failed to map stack frame");
        }
        current_frame_slot += 1;
    }
    // ADR-0005 memory grant: pre-provision the child's heap (and the llm
    // worker stacks) from the dedicated agent-memory untypeds. Failure is
    // fatal to the spawn — an agent must never run on a partial heap.
    //
    // VfsServer is exempt alongside Registry (8aabe1d): the crate carries
    // no allocator — every buffer is a static or stack frame (WRITE_STAGE,
    // the 2 KiB serve buffer) — so a heap grant can never be touched, and
    // on the full initramfs the llm grant leaves <512 pool pages, so the
    // spawn would be rejected here and the storage profile would never see
    // "[VFS] alive".
    if agent_kind != AgentKind::Registry && agent_kind != AgentKind::VfsServer {
        provision_zeroed_region(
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
    guard.tcb_bound = true;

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
    guard.tcb_started = true;
    guard.commit();

    Ok(())
}

<<<<<<< HEAD
/// Lane-01 `run <name>` (shell UX): spawn a generic component by name.
///
/// Unlike `spawn_agent` — which derives every root-CNode slot from a
/// boot-time `agent_idx` and grants a kind-sized heap from the fixed
/// AGENT_MEM untypeds — a `run`-spawned component takes its slots from
/// the caller's dedicated dynamic-spawn row and recycles ONE root frame
/// slot for every mapped page. R-19-3/REV-02 note: `SYS_CNODE_REVOKE`
/// now unmaps-and-frees the object, so the old "revoke the recycle slot,
/// the child PTE keeps the frame alive" pattern would tear down every
/// page it installed. Instead each mapped frame cap is MOVED into the
/// component's own CNode (the grant tank pattern, without a separate
/// tank object): the cap stays live, so the frame object and the child
/// mapping stay live, and the component ends up holding caps to its own
/// memory. Bank base CHILD_FRAME_BANK_BASE sits above every
/// CHILD_CSPACE_* contract slot.
///
/// Heap: `heap_pages` pages are granted at AGENT_HEAP_BASE from the
/// bootstrap untyped via the same recycling slot — bounded and
/// independent of the (typically exhausted) AGENT_MEM pool. Pass 0 to
/// skip the grant entirely.
///
/// Returns true only when the component's TCB was started.
/// `untyped_cptr` selects which pool every retype draws from. The
/// bootstrap untyped (slot 1, 4 MiB) is exhausted by boot-time objects,
/// so the `run`-spawn path passes CPTR_FRAME_UNTYPED — the kernel does
/// not restrict object types per untyped, only the RAM/IoMem split.
=======

// --- LANE-03: mid-spawn rollback journal for the dynamic `run` path ----
//
// Mirrors the SpawnGuard discipline spawn_agent/spawn_virtio_driver use:
// every error return between `vspace_create` and the final `tcb_start`
// would otherwise strand the TCB/CNode/endpoint/scratch caps, the banked
// component frames, and - once `tcb_create` landed - a bound scheduler
// thread. `DynSpawnGuard` records each root-CNode slot the spawn
// populates; `Drop` before `commit()` revokes them all.
//
// Revoke ordering is load-bearing:
//   1. `tcb_delete` first - a bound thread pins the child CNode as its
//      `cspace_root`, so the CNode object cannot be freed until the
//      thread is gone.
//   2. The child CNode BEFORE the other object slots - while that CNode
//      lives, the mints banked inside it keep the TCB/endpoint/frame
//      objects referenced and their revokes would retain
//      (SYS_ERR_RECLAIM_RETAINED) instead of freeing them.
//
// Documented residual (bounded, by design): the doomed VSpace -
// SYS_VSPACE_CREATE registers under the caller's CSpace and there is no
// destroy syscall; bounded by the per-owner VSpace quota, then create
// fails closed. The TCB object itself is scheduler-pinned - the cap is
// revoked so the row goes cold (the next spawn retypes a fresh TCB) and
// the pinned slot is the bounded residual.
struct DynSpawnGuard {
    /// Root-CNode slot of the child TCB cap (u64::MAX = not retyped).
    /// On a warm row the pre-existing cap is tracked too - a failed
    /// respawn revokes it so the row returns fully cold.
    tcb_slot: u64,
    /// `tcb_create` bound the object to a thread - delete before revoke.
    tcb_bound: bool,
    /// Root-CNode slot of the child CNode cap (u64::MAX = not retyped).
    cnode_slot: u64,
    /// Root-CNode slot of the child self-endpoint cap.
    endpoint_slot: u64,
    /// Root-CNode slot of the scratch-frame cap.
    scratch_slot: u64,
    /// Set once the doomed VSpace was created - reported (not reclaimed)
    /// in the rollback marker as the documented residual.
    vspace_created: bool,
    committed: bool,
}

impl DynSpawnGuard {
    fn new() -> Self {
        DynSpawnGuard {
            tcb_slot: u64::MAX,
            tcb_bound: false,
            cnode_slot: u64::MAX,
            endpoint_slot: u64::MAX,
            scratch_slot: u64::MAX,
            vspace_created: false,
            committed: false,
        }
    }

    fn commit(&mut self) {
        self.committed = true;
    }
}

impl Drop for DynSpawnGuard {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        let allocated = (self.tcb_slot != u64::MAX)
            || (self.cnode_slot != u64::MAX)
            || (self.endpoint_slot != u64::MAX)
            || (self.scratch_slot != u64::MAX);
        if !allocated && !self.vspace_created {
            return;
        }
        // 1. A bound thread pins the child CNode (`CspaceRoot`) - delete
        //    it first. Errors are non-fatal: the revokes still run.
        if self.tcb_bound {
            let _ = tcb_delete(self.tcb_slot);
        }
        let mut revoked = 0u64;
        let mut retained = 0u64;
        let mut failed = 0u64;
        let mut revoke = |slot: u64| {
            let r = cnode_revoke(slot);
            if r == 0 {
                revoked += 1;
            } else if r == u64::MAX {
                failed += 1;
            } else {
                retained += 1;
            }
        };
        // 2. The child CNode first - while it lives, the staged mints
        //    keep the objects below referenced and revokes would retain.
        if self.cnode_slot != u64::MAX {
            revoke(self.cnode_slot);
        }
        // 3. Object slots (endpoint, scratch frame).
        if self.endpoint_slot != u64::MAX {
            revoke(self.endpoint_slot);
        }
        if self.scratch_slot != u64::MAX {
            revoke(self.scratch_slot);
        }
        // 4. The TCB cap - the object itself is scheduler-pinned (the
        //    bounded residual); the cap dies so the row is cold again.
        if self.tcb_slot != u64::MAX {
            revoke(self.tcb_slot);
        }
        print("[loader] dyn-spawn rollback: revoked=");
        crate::print_u64(revoked);
        print(" retained=");
        crate::print_u64(retained);
        print(" failed=");
        crate::print_u64(failed);
        if self.vspace_created {
            print(" vspace-leaked=1");
        }
        print("
");
    }
}

/// Lane-03 (spawn-srv): spawn a `run`-requested component into a dynamic
/// row. Same CHILD_CSPACE contract as `spawn_agent`, but every typed
/// object is retyped out of `untyped_cptr` (the dedicated frame untyped —
/// the bootstrap untyped is exhausted by boot-time TCB retypes) and every
/// mapped page's frame cap is *banked into the child's own CNode* so the
/// whole subtree is reclaimable with one `cnode_revoke` on the child's
/// root CNode cap.
///
/// `tcb_reuse` selects the row-reuse path: a killed component keeps its
/// TCB cap in `tcb_slot` (SYS_TCB_DELETE unbinds the dead generation but
/// TCB objects are scheduler-managed and survive), so a respawn on the
/// same row skips the retype and rebinds the existing object through
/// `tcb_create`. On a fresh row `tcb_reuse == false` retypes first.
>>>>>>> e9c038c (feat(L03): dyn-spawn reap — kill/exit revokes TCB/CNode/endpoint/scratch/VSpace, rows reusable)
pub fn spawn_component(
    elf_data: &[u8],
    cnode_slot: u64,
    tcb_slot: u64,
    endpoint_slot: u64,
    scratch_slot: u64,
    recycle_slot: u64,
    arg0: u64,
    heap_pages: u64,
    untyped_cptr: u64,
<<<<<<< HEAD
=======
    tcb_reuse: bool,
>>>>>>> e9c038c (feat(L03): dyn-spawn reap — kill/exit revokes TCB/CNode/endpoint/scratch/VSpace, rows reusable)
) -> bool {
    print("[loader] Spawning component (dynamic, run-mediated)...\n");
    let image = match elfplan::ElfImage::parse(elf_data, USER_SPACE_LIMIT) {
        Ok(image) => image,
        Err(_) => {
            print("[loader] invalid ELF\n");
            return false;
        }
    };

<<<<<<< HEAD
=======
    // LANE-03: rollback journal - any error return below revokes every
    // recorded slot (and deletes a half-bound thread) via Drop.
    let mut guard = DynSpawnGuard::new();
>>>>>>> e9c038c (feat(L03): dyn-spawn reap — kill/exit revokes TCB/CNode/endpoint/scratch/VSpace, rows reusable)
    let vspace_phys = vspace_create();
    if vspace_phys == u64::MAX {
        print("[loader] Failed to create VSpace\n");
        return false;
    }
<<<<<<< HEAD
    if retype_tcb_from(untyped_cptr, tcb_slot) == u64::MAX {
        print("[loader] Failed to allocate TCB\n");
        return false;
    }
=======
    guard.vspace_created = true;
    if !tcb_reuse {
        if retype_tcb_from(untyped_cptr, tcb_slot) == u64::MAX {
            print("[loader] Failed to allocate TCB\n");
            return false;
        }
    }
    // A cold row that passed the retype - and a warm row whose cap
    // survived the last kill - both hold a TCB cap here; record the
    // slot either way so a later failure revokes it.
    guard.tcb_slot = tcb_slot;
>>>>>>> e9c038c (feat(L03): dyn-spawn reap — kill/exit revokes TCB/CNode/endpoint/scratch/VSpace, rows reusable)
    if retype_cnode_from_into(untyped_cptr, cnode_slot, 12) == u64::MAX {
        print("[loader] Failed to allocate CNode\n");
        return false;
    }
<<<<<<< HEAD
=======
    guard.cnode_slot = cnode_slot;
>>>>>>> e9c038c (feat(L03): dyn-spawn reap — kill/exit revokes TCB/CNode/endpoint/scratch/VSpace, rows reusable)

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
    if crate::runtime::retype_endpoint_from(untyped_cptr, endpoint_slot) == u64::MAX {
        print("[loader] Failed to allocate Self Endpoint\n");
        return false;
    }
<<<<<<< HEAD
=======
    guard.endpoint_slot = endpoint_slot;
>>>>>>> e9c038c (feat(L03): dyn-spawn reap — kill/exit revokes TCB/CNode/endpoint/scratch/VSpace, rows reusable)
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
    if crate::runtime::retype_frame_4k_from_into(untyped_cptr, scratch_slot) == u64::MAX {
        print("[loader] Failed to allocate Scratch Frame\n");
        return false;
    }
<<<<<<< HEAD
=======
    guard.scratch_slot = scratch_slot;
>>>>>>> e9c038c (feat(L03): dyn-spawn reap — kill/exit revokes TCB/CNode/endpoint/scratch/VSpace, rows reusable)
    if cnode_mint(
        scratch_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SCRATCH_FRAME_SLOT,
        // SEC-15 strict decode: SYS_CNODE_MINT rejects rights outside
        // CapRights::ALL — same fix as spawn_agent above.
        libveridian::types::CapRights::RW.0
            | libveridian::types::CapRights::GRANT.0
            | libveridian::types::CapRights::REVOKE.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject Scratch Frame\n");
        return false;
    }

    // Component-owned frame caps are banked into the child's own CNode
    // starting here — above the CHILD_CSPACE_* contract slots (0..=5),
    // the LLM worker window (256..=288), and the virtio device slot
    // (320), none of which a `run`-spawned component receives.
    const CHILD_FRAME_BANK_BASE: u64 = 512;
    // The child CNode is 12-bit: 4096 - 512 = 3584 bankable frames
    // (~14 MiB) per component — generous for any initramfs member.
    const CHILD_FRAME_BANK_CAPACITY: u64 = 4096 - CHILD_FRAME_BANK_BASE;

    // Map a page into the child through `recycle_slot`: retype, fill via
    // the init-side scratch window, map into the child VSpace, then move
    // the frame cap into the child CNode so the slot is free for the
    // next page while the object (and the child's PTE) stays alive.
    // `src_len == 0` means "no file bytes" (stack/heap/BSS pages).
    let mut banked: u64 = 0;
    let scratch_base = SCRATCH_VADDR;
    let mut map_page = |vspace_phys: u64,
                        page_vaddr: u64,
                        src_off: u64,
                        dst_off: u64,
                        src_len: u64,
                        flags: u64,
                        elf_data: &[u8]| -> bool {
        if banked >= CHILD_FRAME_BANK_CAPACITY {
            print("[loader] component frame bank full\n");
            return false;
        }
        if retype_frame_4k_from_into(untyped_cptr, recycle_slot) == u64::MAX {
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
        // The frame is mapped into the child: hand its cap to the
        // component's CNode (a live cap keeps object + PTE alive). If
        // the hand-off fails the spawn is abandoned — revoke is then the
        // correct cleanup: R-19-3 unmaps the child PTE and frees the
        // frame rather than leaving an owned-but-unreachable mapping.
        if cnode_move(recycle_slot, cnode_slot, CHILD_FRAME_BANK_BASE + banked) == u64::MAX {
            print("[loader] failed to bank component frame cap\n");
            let _ = cnode_revoke(recycle_slot);
            return false;
        }
        banked += 1;
        true
    };

    for seg in image.load_segments() {
        let mut flags = 0;
        if seg.flags & elfplan::PF_X != 0 {
            flags |= veridian_shared::syscall_abi::FRAME_MAP_EXEC;
        }
        if seg.flags & elfplan::PF_W != 0 {
            flags |= veridian_shared::syscall_abi::FRAME_MAP_WRITE;
        }
        let mut page_vaddr = seg.start_page();
        for _ in 0..seg.page_count() {
            let (src_off, dst_off, src_len) = match seg.file_range_for_page(page_vaddr) {
                Some((file_offset, copy_len, dst_page_offset)) => {
                    (file_offset, dst_page_offset as u64, copy_len as u64)
                }
                None => (0, 0, 0),
            };
            if !map_page(vspace_phys, page_vaddr, src_off, dst_off, src_len, flags, elf_data) {
                return false;
            }
            page_vaddr += elfplan::PAGE_SIZE;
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

    // Bounded heap grant at AGENT_HEAP_BASE — retype through the
    // recycling slot out of `untyped_cptr` so the AGENT_MEM pool is
    // never touched (and, for `run`, neither is the exhausted bootstrap
    // untyped).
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
<<<<<<< HEAD
=======
    // A bound thread exists from here on - Drop must delete it before
    // the CNode revoke can free the CNode object it pins.
    guard.tcb_bound = true;
>>>>>>> e9c038c (feat(L03): dyn-spawn reap — kill/exit revokes TCB/CNode/endpoint/scratch/VSpace, rows reusable)
    if tcb_configure(tcb_slot, image.entry(), stack_top, vspace_phys, cnode_slot) == u64::MAX {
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
<<<<<<< HEAD
=======
    guard.commit();
>>>>>>> e9c038c (feat(L03): dyn-spawn reap — kill/exit revokes TCB/CNode/endpoint/scratch/VSpace, rows reusable)
    print("[loader] Component spawned successfully!\n");
    true
}
