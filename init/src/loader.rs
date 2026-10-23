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

/// ELF, scratch and stack pages use the dedicated frame untyped (slot
/// 23 — the NON-resettable pool). The dynamic-spawn path does NOT come
/// through here: `spawn_component` sources its pages from
/// `CPTR_SPAWN_UNTYPED` directly so the resettable shadow and the
/// pool-cycle reset stay honest. Keep the bootstrap untyped available
/// for CNodes, TCBs and the grant tanks.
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

/// Dedicated resource slots for the virtio-net claimer agent
/// (lane-08 round-5 — the `netd` seam).
///
/// Same out-of-range constraint as the blk driver and vfs_server:
/// `FRAME_ALLOC_START + 5*1000 = 5500` exceeds the init root CNode's
/// 2^12 slots, so the claimer uses cnode/tcb slots 250/251 (index 5)
/// and a dedicated frame window at 3300..3500 — between the P8
/// init-image frames (3100+, a few dozen pages) and the LLM worker
/// windows (3500/3600). The claimer is a single tiny ELF (~2 code
/// pages + 4 stack pages + 1 zeroed .g3_dma page inside the image).
const NET_CLAIMER_AGENT_IDX: u64 = 5;
const NET_CLAIMER_FRAME_BASE: u64 = 3300;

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
///   * the doomed VSpace — reclaimed by `SYS_VSPACE_DESTROY` (step 7):
///     the owner-exact teardown releases the `CREATED_VSPACES` record,
///     page tables and PML4. Only a REFUSED destroy (live-CPU affinity,
///     mid-destroy claim, or a live-table observer pin — none reachable
///     from a never-started doomed child) still reports
///     `vspace-leaked=1`; the orphan sweep remains the backstop if
///     init's own CSpace ever dies with records outstanding;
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

/// LANE-09 rollback outcome counters — `SpawnGuard::drop` bumps exactly
/// one of these per rollback that journaled a VSpace: `DESTROYED` when
/// the owner-exact `SYS_VSPACE_DESTROY` released the record, `LEAKED`
/// when the kernel refused it (the bounded `vspace-leaked=1` residual).
/// Always maintained (not probe-gated) so the tally stays honest on
/// production boots; the scripted probe reads deltas around its forced
/// failures — it is also the small status read the spawn service
/// otherwise lacked for surfacing post-rollback VSpace outcomes.
pub(crate) static ROLLBACK_VSPACE_DESTROYED: AtomicUsize = AtomicUsize::new(0);
pub(crate) static ROLLBACK_VSPACE_LEAKED: AtomicUsize = AtomicUsize::new(0);

/// Last VSpace root a `spawn_agent` attempt registered — the probe reads
/// this to post-check that the doomed record is really gone (a second
/// `SYS_VSPACE_DESTROY` on it must refuse). Written on every spawn, not
/// just probe builds: a stale value is harmless outside the probe.
pub(crate) static PROBE_LAST_VSPACE_ROOT: AtomicUsize = AtomicUsize::new(usize::MAX);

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
    /// Set once the doomed VSpace was created — destroyed in `drop` via
    /// `SYS_VSPACE_DESTROY` (see step 7); only reported as `vspace-leaked`
    /// when the kernel refuses the teardown.
    vspace_created: bool,
    /// The `vspace_create` handle (PML4 phys) — `u64::MAX` when not
    /// recorded. Kept separate from `vspace_created` so a path that
    /// flags creation without recording the handle still reports the
    /// residual instead of destroying an arbitrary root.
    vspace_root: u64,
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
            vspace_root: u64::MAX,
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

        // 7. The doomed VSpace — LAST, strictly after every cap revoke
        //    above. A frame revoke unmaps its leaf PTEs through
        //    `unmap_frame_translations`, which must pin the still-live
        //    registry record before walking the tables — destroying
        //    first would flip every leaf frame to RETAINED orphans.
        //    With the leaves gone, `SYS_VSPACE_DESTROY` reclaims the
        //    page-table frames + PML4 + the record; its leaf walk skips
        //    any cap-owned frame a retained revoke left behind (the
        //    mapping dies with the tables and `drop_dead_vspace_records`
        //    retires the stale record, unblocking the orphan drain).
        //    Owner-exact, so only a record init itself registered can be
        //    destroyed; a refusal leaves the VSpace intact and is
        //    reported below as the bounded `vspace-leaked` residual.
        let mut vspace_destroyed = false;
        if self.vspace_created && self.vspace_root != u64::MAX {
            vspace_destroyed = vspace_destroy(self.vspace_root) == 0;
        }

        print("[loader] spawn rollback: revoked=");
        crate::print_u64(revoked);
        print(" retained=");
        crate::print_u64(retained);
        print(" failed=");
        crate::print_u64(failed);
        if vspace_destroyed {
            ROLLBACK_VSPACE_DESTROYED.fetch_add(1, Ordering::Relaxed);
            print(" vspace-destroyed=1");
        } else if self.vspace_created {
            ROLLBACK_VSPACE_LEAKED.fetch_add(1, Ordering::Relaxed);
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
    guard.vspace_root = vspace_phys;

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

    // LANE-08 IRQ stage-1: the interrupt delivery pair. Slot 6 is the
    // Notification the kernel signals when the virtio-blk MSI-X vector
    // arrives; slot 7 is a narrowed Interrupt capability covering exactly
    // VIRTIO_BLK_IRQ_TOKEN (the badge packs (end<<16)|start, same
    // convention as the keyboard IRQ-1 mint). Both are minted into the
    // child CSpace — the driver binds them at init and falls back to
    // polling if the bind is refused. Failing HERE is a spawn error (the
    // contract is ours to provide), while a refused BIND in the driver is
    // a graceful degrade — that asymmetry is deliberate.
    let irq_notif_slot = provider_endpoint_slot + 2; // init slot 332
    if crate::runtime::retype_notification(irq_notif_slot) == u64::MAX {
        return Err("failed to allocate driver IRQ notification");
    }
    guard.track(irq_notif_slot);
    if cnode_mint(
        irq_notif_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_VIRTIO_IRQ_NOTIF_SLOT,
        libveridian::types::CapRights::RW.0,
        0,
    ) == u64::MAX
    {
        return Err("failed to inject driver IRQ notification");
    }
    let irq_token = veridian_shared::slot_layout::VIRTIO_BLK_IRQ_TOKEN;
    let irq_badge = (irq_token << 16) | irq_token;
    if cnode_mint(
        veridian_shared::syscall_abi::CSPACE_INTERRUPT_SLOT,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_VIRTIO_IRQ_CAP_SLOT,
        libveridian::types::CapRights::RW.0,
        irq_badge,
    ) == u64::MAX
    {
        return Err("failed to mint driver IRQ capability");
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

    if tcb_create(tcb_slot, VIRTIO_DRIVER_AGENT_IDX, 0) == u64::MAX {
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

/// Lane-08 round-5: spawn the virtio-net claimer — the minimal ring-3
/// proof that a net device registered in `VIRTIO_DEVICES` can be bound,
/// configured, and driven through `SYS_VIRTIO_*`. Deliberately smaller
/// than `spawn_virtio_driver`: the claimer serves nothing, receives no
/// endpoints, and polls its used ring (no IRQ notification pair) — the
/// only child capability is the VirtioDevice minted by `virtio_bind`.
/// If no virtio-net device was registered at boot (no NIC in QEMU) the
/// bind fails cleanly and the caller logs a SKIP — never a FAIL: the
/// claim-chain is optional, the kernel net path remains the owner.
pub fn spawn_net_claimer(elf_data: &[u8]) -> Result<(), &'static str> {
    print("[loader] Spawning virtio-net claimer agent...\n");
    let cnode_slot = AGENT_CNODE_SLOT + NET_CLAIMER_AGENT_IDX * 10;
    let tcb_slot = AGENT_TCB_SLOT + NET_CLAIMER_AGENT_IDX * 10;
    let mut guard = SpawnGuard::new();

    let image = elfplan::ElfImage::parse(elf_data, USER_SPACE_LIMIT).map_err(|_| "invalid ELF")?;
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
    guard.vspace_root = vspace_phys;

    if retype_tcb(tcb_slot) == u64::MAX {
        return Err("failed to allocate TCB");
    }
    guard.tcb_slot = tcb_slot;
    if retype_cnode_into(cnode_slot, 12) == u64::MAX {
        return Err("failed to allocate CNode");
    }
    guard.cnode_slot = cnode_slot;

    // The one capability the claimer needs: bind the registered net
    // device (broker handoff, same mint-once latch as blk). `r10` is the
    // VIRTIO_DEVICES handle — blk registers first at index 0, net at 1
    // (run_boot_test precedes run_net_boot_test). Scan the table rather
    // than assume the index: an already-handled entry (blk bound above)
    // refuses with `AlreadyHandedOff`, so the first successful bind IS
    // the net device — and the claimer's `SYS_VIRTIO_READ_CFG` probe
    // (net carries a device_cfg window; blk refuses) fails closed if a
    // profile ever stages the claimer without the blk driver.
    let mut bound = false;
    for handle in 0..veridian_shared::slot_layout::MAX_VIRTIO_BIND_HANDLES {
        if libveridian::syscalls::virtio_bind(
            cnode_slot,
            libveridian::types::CHILD_CSPACE_VIRTIO_DEVICE_SLOT,
            crate::runtime::CPTR_POLICY_CAP,
            handle,
        )
        .is_ok()
        {
            bound = true;
            break;
        }
    }
    if !bound {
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

    let mut current_frame_slot = NET_CLAIMER_FRAME_BASE;
    map_elf_image(&image, vspace_phys, &mut current_frame_slot, &mut guard)?;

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

    if tcb_create(tcb_slot, NET_CLAIMER_AGENT_IDX, 0) == u64::MAX {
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
    print("[loader] virtio-net claimer spawned successfully!\n");
    Ok(())
}

/// LANE-08 netd: spawn the persistent virtio-net *daemon* — the service
/// half of the claimer proof. Identical device-claim path (loader-side
/// `virtio_bind` scan: blk's claimed handle refuses, net's binds) plus
/// the two service capabilities `vfs_server` carries: the registry
/// endpoint minted to `CHILD_CSPACE_REGISTRY_SLOT` and netd's own
/// request endpoint minted to `CHILD_CSPACE_SELF_ENDPOINT_SLOT`, which
/// netd registers as `net` and serves on `SYS_RECV_TIMEOUT`. One
/// endpoint, one thread: the receive timeout IS the packet pump — every
/// timeout tick drains the RX used-ring. No IRQ pair (poll mode, same
/// bounded-spin budgets as the claimer) and no provider TCB.
/// `NET_CLAIMER_AGENT_IDX` is reused: netd and the one-shot claimer are
/// never staged into the same image.
pub fn spawn_netd(elf_data: &[u8]) -> Result<(), &'static str> {
    print("[loader] Spawning virtio-net daemon (netd)...\n");
    let cnode_slot = AGENT_CNODE_SLOT + NET_CLAIMER_AGENT_IDX * 10;
    let tcb_slot = AGENT_TCB_SLOT + NET_CLAIMER_AGENT_IDX * 10;
    let mut guard = SpawnGuard::new();

    let image = elfplan::ElfImage::parse(elf_data, USER_SPACE_LIMIT).map_err(|_| "invalid ELF")?;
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
    guard.vspace_root = vspace_phys;

    if retype_tcb(tcb_slot) == u64::MAX {
        return Err("failed to allocate TCB");
    }
    guard.tcb_slot = tcb_slot;
    if retype_cnode_into(cnode_slot, 12) == u64::MAX {
        return Err("failed to allocate CNode");
    }
    guard.cnode_slot = cnode_slot;

    // Device ownership first (same scan as spawn_net_claimer): the first
    // bindable VIRTIO_DEVICES handle is the net device — blk's is already
    // claimed in every profile that stages both.
    let mut bound = false;
    for handle in 0..veridian_shared::slot_layout::MAX_VIRTIO_BIND_HANDLES {
        if libveridian::syscalls::virtio_bind(
            cnode_slot,
            libveridian::types::CHILD_CSPACE_VIRTIO_DEVICE_SLOT,
            crate::runtime::CPTR_POLICY_CAP,
            handle,
        )
        .is_ok()
        {
            bound = true;
            break;
        }
    }
    if !bound {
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
    if cnode_mint(
        CPTR_REGISTRY_ENDPOINT,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_REGISTRY_SLOT,
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        return Err("failed to inject registry endpoint");
    }

    // The endpoint netd registers as `net` and serves requests on —
    // RW|GRANT so the kernel accepts it into IPC transfer slots. Slot
    // note: the usual self-endpoint formula `300 + idx*10` lands idx 5
    // at 350, which is INSIDE the merged VFS server's frame window
    // (342..490) — retype fails "destination slot already occupied".
    // The dyn-spawn comment already documents that overlap; netd's
    // endpoint instead takes 2142 in the 2136..2149 gap, beside the
    // spawn-srv session endpoints (2140/2141), and is drawn from the
    // frame untyped like them (the bootstrap untyped is at watermark).
    let service_endpoint_slot = 2142;
    if crate::runtime::retype_endpoint_from(
        crate::runtime::CPTR_FRAME_UNTYPED,
        service_endpoint_slot,
    ) == u64::MAX
    {
        return Err("failed to allocate netd service endpoint");
    }
    guard.track(service_endpoint_slot);
    if cnode_mint(
        service_endpoint_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        libveridian::types::CapRights::RW.0 | libveridian::types::CapRights::GRANT.0,
        0,
    ) == u64::MAX
    {
        return Err("failed to inject netd service endpoint");
    }

    let mut current_frame_slot = NET_CLAIMER_FRAME_BASE;
    map_elf_image(&image, vspace_phys, &mut current_frame_slot, &mut guard)?;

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

    if tcb_create(tcb_slot, NET_CLAIMER_AGENT_IDX, 0) == u64::MAX {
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
    print("[loader] virtio-net daemon spawned successfully!\n");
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
    guard.vspace_root = vspace_phys;
    PROBE_LAST_VSPACE_ROOT.store(vspace_phys as usize, Ordering::Relaxed);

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
    if tcb_create(tcb_slot, agent_idx, 0) == u64::MAX {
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

/// Lane-09 (untyped exhaustion): why `spawn_component` can fail. The
/// pool carve it needs is the one resource class a `run` failure can
/// name precisely: `UntypedExhausted` is returned ONLY when the
/// frame-untyped shadow preflight says the whole carve sequence cannot
/// fit (frameut.rs — monotonic watermark, never reclaimed). Every other
/// stage failure stays `Failed`, the generic rollback path — a mid-spawn
/// retype refusal is not attributed to exhaustion because the same
/// syscall also covers occupied slots and full registries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnFail {
    /// The slot-23 frame pool cannot cover the spawn's whole carve
    /// sequence — permanent for this boot (the pool never reclaims).
    UntypedExhausted,
    /// Any other stage failure — ELF, VSpace, mint, map, TCB control.
    Failed,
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
///
/// `argv` is the raw startup-argument tail the shell staged for the
/// `run` request (empty = none). A non-empty tail is copied into a
/// dedicated page at `CHILD_ARGV_VADDR` — banked into the child CNode
/// like every other component frame, so the row reap revokes it with
/// the subtree — and the packed `(len << 48) | va` descriptor rides
/// `SYS_TCB_CREATE` rdx into the TCB, from which `SYS_TCB_CONFIGURE`
/// seeds the child's initial RDI/RSI. Empty `argv` leaves the
/// descriptor 0 and the historical zeroed entry registers.
///
/// `exec_ep_slot` names a *child* CSpace slot to receive a WRITE mint
/// of `endpoint_slot` (the row's own endpoint) before the thread
/// starts — `u64::MAX` means none (the `run` path). The lane-05 GCP
/// exec agent passes 4, the `EXEC_EP_SLOT` `hello` rendezvouses its
/// exit goodbye on: the mint makes the send succeed (it blocks until
/// the agent pops it), which is the only path that lets a
/// goodbye-contract child reach `SYS_PROCESS_EXIT` under the exec row.
/// `run` children get no slot-4 cap, so `hello` keeps its observed
/// send-fails → park behaviour there.
///
/// LANE-09 (untyped exhaustion surface): before `vspace_create` —
/// before ANY doomed object exists — `frameut::spawn_preflight`
/// simulates the whole carve sequence against the shadow watermark of
/// `untyped_cptr` (the only source this path uses). A short pool is a
/// typed `UntypedExhausted` refusal, not a PT_LOAD-range walk of doomed
/// retypes: identical to `check_agent_image_budget`'s fail-fast
/// contract for the image pool, and what lets the spawn service answer
/// `run` with "frame pool exhausted" instead of the generic failure.
/// The check is advisory, not a reservation (spawn-srv and the GCP
/// agent both consume the pool); a loser of the race still lands on
/// the generic rollback below.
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
    tcb_reuse: bool,
    argv: &[u8],
    exec_ep_slot: u64,
) -> Result<(), SpawnFail> {
    print("[loader] Spawning component (dynamic, run-mediated)...\n");
    let image = match elfplan::ElfImage::parse(elf_data, USER_SPACE_LIMIT) {
        Ok(image) => image,
        Err(_) => {
            print("[loader] invalid ELF\n");
            return Err(SpawnFail::Failed);
        }
    };

    // LANE-09: spawn-pool preflight — the carve demand is known
    // exactly once the ELF parses: CNode + endpoint + scratch + one
    // 4 KiB frame per mapped page (ELF PT_LOAD + 4 stack + heap_pages
    // + argv page). The TCB is deliberately excluded: it carves slot
    // 23 (immortal scheduler-pinned objects never enter the resettable
    // pool). Only consulted when this spawn draws on the dedicated
    // spawn pool — a caller sourcing a different untyped keeps the
    // legacy behavior (the shadow models slot 19 only).
    if untyped_cptr == crate::runtime::CPTR_SPAWN_UNTYPED {
        let image_pages: u64 = image
            .load_segments()
            .map(|seg| seg.page_count() as u64)
            .sum();
        let argv_pages = u64::from(!argv.is_empty());
        let need_pages = image_pages + crate::frameut::STACK_PAGES + heap_pages + argv_pages;
        if crate::frameut::spawn_preflight(need_pages).is_none() {
            print("[loader] spawn refused: spawn-untyped exhausted — ");
            print("[MM] spawnpool free=");
            crate::print_u64(crate::frameut::free_bytes());
            print(" need_pages=");
            crate::print_u64(need_pages);
            print("\n");
            return Err(SpawnFail::UntypedExhausted);
        }
    }

    // LANE-03: rollback journal - any error return below revokes every
    // recorded slot (and deletes a half-bound thread) via Drop.
    let mut guard = DynSpawnGuard::new();
    let vspace_phys = vspace_create();
    if vspace_phys == u64::MAX {
        print("[loader] Failed to create VSpace\n");
        return Err(SpawnFail::Failed);
    }
    guard.vspace_created = true;
    if !tcb_reuse {
        // LANE-09: the TCB is the ONE spawn-carved object sourced
        // OUTSIDE `untyped_cptr`. A TCB object is scheduler-pinned
        // for the boot's life (deletion only defers to the reclaim
        // ring — the object never returns to the pool), so charging
        // the resettable spawn pool would pin `SYS_UNTYPED_RESET`'s
        // live-children gate forever. Slot 23 keeps the bounded
        // per-boot TCB footprint; warm rows rebind instead.
        if retype_tcb_from(CPTR_FRAME_UNTYPED, tcb_slot) == u64::MAX {
            print("[loader] Failed to allocate TCB\n");
            return Err(SpawnFail::Failed);
        }
    }
    // A cold row that passed the retype - and a warm row whose cap
    // survived the last kill - both hold a TCB cap here; record the
    // slot either way so a later failure revokes it.
    guard.tcb_slot = tcb_slot;
    if retype_cnode_from_into(untyped_cptr, cnode_slot, 12) == u64::MAX {
        print("[loader] Failed to allocate CNode\n");
        return Err(SpawnFail::Failed);
    }
    guard.cnode_slot = cnode_slot;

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
        return Err(SpawnFail::Failed);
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
        return Err(SpawnFail::Failed);
    }
    if crate::runtime::retype_endpoint_from(untyped_cptr, endpoint_slot) == u64::MAX {
        print("[loader] Failed to allocate Self Endpoint\n");
        return Err(SpawnFail::Failed);
    }
    guard.endpoint_slot = endpoint_slot;
    if cnode_mint(
        endpoint_slot,
        cnode_slot,
        libveridian::types::CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        libveridian::types::CapRights::RW.0 | libveridian::types::CapRights::GRANT.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject Self Endpoint\n");
        return Err(SpawnFail::Failed);
    }
    // Optional exec-goodbye channel: a second mint of the same endpoint
    // at the caller-named child slot with WRITE rights only — the child
    // may send its exit notification on it but can never receive on the
    // row's own endpoint. Minted before tcb_start, so the child's
    // goodbye path can never observe the slot empty.
    if exec_ep_slot != u64::MAX
        && cnode_mint(
            endpoint_slot,
            cnode_slot,
            exec_ep_slot,
            libveridian::types::CapRights::WRITE.0,
            0,
        ) == u64::MAX
    {
        print("[loader] Failed to inject Exec Endpoint\n");
        return Err(SpawnFail::Failed);
    }
    if crate::runtime::retype_frame_4k_from_into(untyped_cptr, scratch_slot) == u64::MAX {
        print("[loader] Failed to allocate Scratch Frame\n");
        return Err(SpawnFail::Failed);
    }
    guard.scratch_slot = scratch_slot;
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
        return Err(SpawnFail::Failed);
    }

    // Component-owned frame caps are banked into the child's own CNode
    // starting here — above the CHILD_CSPACE_* contract slots (0..=5),
    // the LLM worker window (256..=288), and the virtio device slot
    // (320), none of which a `run`-spawned component receives.
    const CHILD_FRAME_BANK_BASE: u64 = 512;
    // The child CNode is 12-bit: 4096 - 512 = 3584 bankable frames
    // (~14 MiB) per component — generous for any initramfs member.
    const CHILD_FRAME_BANK_CAPACITY: u64 = 4096 - CHILD_FRAME_BANK_BASE;

    // Fixed VA of the startup-argument page inside the component VSpace:
    // clear of the agent.ld image (0x400000..), the heap window
    // (0x5000_0000_0000+) and the 4-page main stack
    // (0x7FFF_FFFE_0000..0x7FFF_FFFF_0000). The entry ABI hands this VA
    // to the child in RDI — see the argv block below.
    const CHILD_ARGV_VADDR: u64 = 0x7FFF_F000_0000;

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
                return Err(SpawnFail::Failed);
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
            return Err(SpawnFail::Failed);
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
            return Err(SpawnFail::Failed);
        }
    }

    // Lane-03 argv handoff: stage the argument tail into its own page
    // at CHILD_ARGV_VADDR through the same banked-frame machinery as the
    // ELF/stack/heap pages. The page is zero-filled around the arg
    // bytes, so the tail is implicitly NUL-terminated for C-style
    // readers; `len` in RSI remains the authoritative bound.
    let mut argv_desc = 0u64;
    if !argv.is_empty() {
        if argv.len() as u64 > veridian_shared::syscall_abi::USER_ARGV_MAX_LEN {
            print("[loader] argv tail exceeds the arg page\n");
            return Err(SpawnFail::Failed);
        }
        if !map_page(
            vspace_phys,
            CHILD_ARGV_VADDR,
            0,
            0,
            argv.len() as u64,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
            argv,
        ) {
            print("[loader] failed component argv frame\n");
            return Err(SpawnFail::Failed);
        }
        // Bounds proven above — `pack_user_argv` cannot refuse a
        // non-empty in-bound tail at this canonical page VA.
        argv_desc = veridian_shared::syscall_abi::pack_user_argv(
            CHILD_ARGV_VADDR,
            argv.len() as u64,
        )
        .unwrap_or(0);
    }

    if tcb_create(tcb_slot, arg0, argv_desc) == u64::MAX {
        print("[loader] failed to create component TCB\n");
        return Err(SpawnFail::Failed);
    }
    // A bound thread exists from here on - Drop must delete it before
    // the CNode revoke can free the CNode object it pins.
    guard.tcb_bound = true;
    if tcb_configure(tcb_slot, image.entry(), stack_top, vspace_phys, cnode_slot) == u64::MAX {
        print("[loader] failed to configure component TCB\n");
        return Err(SpawnFail::Failed);
    }
    if tcb_set_priority(tcb_slot, 128) == u64::MAX {
        print("[loader] failed to set component priority\n");
        return Err(SpawnFail::Failed);
    }
    // LANE-06 (SMP spawn pinning): while the component is still Inactive,
    // pin it to the first AP (cpu1) via SYS_SET_AFFINITY mask=0x2. For a
    // not-running, not-Ready thread `set_affinity` assigns
    // `assigned_cpu` + `affinity_mask` directly, so the `tcb_start`
    // below enqueues the child on cpu1's per-core queue and the pin
    // keeps `run` components off the BSP console path (the starvation
    // stall this lane targets). Fail-open by design: on a UP boot
    // (online_mask=0x1) the kernel refuses mask 0x2, we print the
    // refusal, and the kernel's own spawn-spread default applies —
    // identical to pre-lane behaviour.
    if libveridian::syscalls::set_affinity(tcb_slot, 0x2) == u64::MAX {
        print("[loader] affinity pin cpu=1 mask=0x2 refused; spawn-spread default kept\n");
    } else {
        print("[loader] affinity pin cpu=1 mask=0x2 ok\n");
    }
    if tcb_start(tcb_slot) == u64::MAX {
        print("[loader] failed to start component TCB\n");
        return Err(SpawnFail::Failed);
    }
    guard.commit();
    print("[loader] Component spawned successfully!\n");
    Ok(())
}

// ─── LANE-09 dynamic-spawn-rollback live probe ──────────────────────────
//
// Feature `lane09-spawn-rollback-probe`, QEMU-gated via
// `tools/ci-boot-smoke.ps1 -Markers lane09-rollback -KernelFeatures
// lane09-spawn-rollback-probe`.
//
// Before this probe, the lane's spawn-rollback evidence was host-model
// only (`mm_spawn_rollback` drives the registry and a synthetic
// frame-cap revoke): no LIVE proof existed that a mid-spawn failure
// under QEMU actually reclaims the doomed `VSpace`. This entry point
// supplies it. Each attempt drives the REAL `spawn_agent` against a
// failure injected after `SYS_VSPACE_CREATE` has registered the doomed
// VSpace, then lets `SpawnGuard::drop` run the production rollback —
// `SYS_VSPACE_DESTROY`, step 7 of `docs/lane09-spawn-oom-audit.md`.
// Nothing outside the normal syscall surface is touched.
//
// The probe ELF is a crafted 8-page `PT_LOAD` image (PROBE_ELF below):
// every real initramfs agent is ~270+ pages, which would push the
// doomed frame window past the free slot ranges (VFS base 342 collides
// with the 491/492 grant tanks; `500 + idx*1000` fits only idx<=3 and
// 3500.. overlaps the live LLM worker windows at 3532+). An 8-page
// image keeps the VfsServer frame window at 342..354 — inside the
// post-VFS gap on this profile (vfs_server.elf is never staged) — while
// `agent_idx` 60..77 gives every attempt a fresh, never-live set of
// cnode/tcb/endpoint/scratch root slots.
//
// Failure-injection ladder (alternates by attempt parity):
//   * `tcb-slot` (even) — the doomed child's TCB root slot is
//     pre-occupied with an endpoint cap, so the first object retype
//     after `vspace_create` fails. The shallowest post-VSpace rollback:
//     `revoked=0 retained=0 failed=0 vspace-destroyed=1` — pure
//     registry-record churn.
//   * `stack-window` (odd) — the first stack-frame slot of the doomed
//     frame window (342 + 8 = 350) is pre-occupied, so the spawn stages
//     its TCB, CNode, mints, endpoint, scratch frame AND all 8 PT_LOAD
//     leaf mappings, then fails at the stack retype. The guard's
//     frame-window revoke walks the still-live doomed page tables (the
//     pin/interlock step 7 relies on) before `SYS_VSPACE_DESTROY` runs.
//     Blockers are endpoints, which revoke cleanly — a TCB blocker
//     would leave the documented scheduler-pinned residual behind.
//
// `PROBE_ATTEMPTS = 18 > MAX_VSPACES_PER_OWNER (16)` is the
// quota-reclamation bound the ask wanted demonstrated live: 18
// sequential failed spawns can only all reach the rollback stage if
// every failed spawn's VSpace record is reclaimed — a single leak
// makes the 17th `vspace_create` refuse. The kernel-side
// `lane09-spawn-rollback-probe` records-live prints put
// `CREATED_VSPACES`' state at register/destroy on the same serial
// line, and the post-attempt double-destroy on PROBE_LAST_VSPACE_ROOT
// must REFUSE — proof the record is gone, not just reported gone.
#[cfg(feature = "lane09-spawn-rollback-probe")]
static PROBE_ELF: [u8; 0x9000] = {
    let mut b = [0u8; 0x9000];
    // ELF64 header: x86-64 EXEC, entry 0x400000, phoff=64, one phdr.
    b[0] = 0x7F;
    b[1] = b'E';
    b[2] = b'L';
    b[3] = b'F';
    b[4] = 2; // ELFCLASS64
    b[5] = 1; // ELFDATA2LSB
    b[6] = 1; // EV_CURRENT
    b[16] = 2; // e_type = ET_EXEC
    b[18] = 0x3E; // e_machine = EM_X86_64
    b[20] = 1; // e_version
    b[26] = 0x40; // e_entry = 0x400000 (LE qword)
    b[32] = 64; // e_phoff
    b[52] = 64; // e_ehsize
    b[54] = 56; // e_phentsize
    b[56] = 1; // e_phnum
    // Program header @64: PT_LOAD R+X, file 0x1000..0x9000 -> 0x400000.
    b[64] = 1; // p_type = PT_LOAD
    b[68] = 5; // p_flags = PF_R|PF_X
    b[73] = 0x10; // p_offset = 0x1000
    b[82] = 0x40; // p_vaddr = 0x400000
    b[97] = 0x80; // p_filesz = 0x8000
    b[105] = 0x80; // p_memsz = 0x8000
    b[113] = 0x10; // p_align = 0x1000
    b
};

#[cfg(feature = "lane09-spawn-rollback-probe")]
pub fn spawn_rollback_probe(registry_spawned: bool) {
    const PROBE_ATTEMPTS: u64 = 18; // > MAX_VSPACES_PER_OWNER (16)
    const PROBE_IDX_BASE: u64 = 60; // agent_idx 60..77 -> slots 800..1071

    print("[LANE09] rollback-probe: begin attempts=");
    crate::print_u64(PROBE_ATTEMPTS);
    print(" registry_up=");
    crate::print_u64(registry_spawned as u64);
    print("\n");

    // Replicate spawn_agent's page count so the deep injection can aim
    // at the FIRST stack-frame slot — one past the last PT_LOAD page.
    let image_pages: u64 = match elfplan::ElfImage::parse(&PROBE_ELF, USER_SPACE_LIMIT) {
        Ok(image) => image
            .load_segments()
            .map(|seg| seg.page_count() as u64)
            .sum(),
        Err(_) => {
            print("[LANE09] rollback-probe: SKIP (PROBE_ELF fails elfplan)\n");
            print("[LANE09] rollback-probe: verdict=FAIL\n");
            return;
        }
    };
    // VfsServer kind stages frames at VFS_SERVER_FRAME_BASE (342); the
    // stack window starts one page past the image. Refuse to run if the
    // doomed window would reach the grant tanks or the 4096-slot root.
    let stack_slot0 = VFS_SERVER_FRAME_BASE + image_pages;
    if stack_slot0 + 4 >= AGENT_MEM_TANK_SLOTS[0] || stack_slot0 + 4 >= 4096 {
        print("[LANE09] rollback-probe: SKIP (doomed frame window overflows)\n");
        print("[LANE09] rollback-probe: verdict=FAIL\n");
        return;
    }

    let destroyed_before = ROLLBACK_VSPACE_DESTROYED.load(Ordering::Relaxed);
    let leaked_before = ROLLBACK_VSPACE_LEAKED.load(Ordering::Relaxed);
    let mut ran = 0u64; // attempts that journaled a VSpace and rolled back
    let mut pre_vspace_skip = 0u64; // setup/injection or pre-VSpace failure
    let mut residual_records = 0u64; // doomed record still live post-rollback
    let mut unexpected_ok = 0u64;

    for attempt in 0..PROBE_ATTEMPTS {
        let idx = PROBE_IDX_BASE + attempt;
        let deep = (attempt & 1) == 1;
        // The doomed child's slots for this idx (spawn_agent formulas).
        let tcb_slot = 201 + idx * 10;
        let blocker = if deep { stack_slot0 } else { tcb_slot };
        print("[LANE09] rollback-probe: attempt=");
        crate::print_u64(attempt);
        if deep {
            print(" injection=stack-window\n");
        } else {
            print(" injection=tcb-slot\n");
        }

        if retype_endpoint(blocker) == u64::MAX {
            print("[LANE09] rollback-probe: setup blocker retype failed\n");
            pre_vspace_skip += 1;
            continue;
        }
        PROBE_LAST_VSPACE_ROOT.store(usize::MAX, Ordering::Relaxed);
        let outcome = spawn_agent(&PROBE_ELF, AgentKind::VfsServer, None, idx);
        // The blocker endpoint must still be there — the injection works
        // only because the spawn could not retype over it.
        let _ = cnode_revoke(blocker);
        match outcome {
            Ok(()) => {
                // Not expected with a live blocker; sweep the real spawn
                // so the next attempt's slots are free either way.
                print("[LANE09] rollback-probe: UNEXPECTED spawn ok\n");
                unexpected_ok += 1;
                let _ = tcb_suspend(tcb_slot);
                let _ = tcb_delete(tcb_slot);
                let _ = cnode_revoke(200 + idx * 10);
                let _ = cnode_revoke(tcb_slot);
                let _ = cnode_revoke(300 + idx * 10);
                let _ = cnode_revoke(301 + idx * 10);
            }
            Err(e) => {
                print("[LANE09] rollback-probe: forced failure: ");
                print(e);
                print("\n");
                let root = PROBE_LAST_VSPACE_ROOT.load(Ordering::Relaxed) as u64;
                if root == u64::MAX {
                    // Failed before vspace_create — no rollback evidence.
                    pre_vspace_skip += 1;
                } else {
                    ran += 1;
                    // Post-rollback proof the record is GONE: a second
                    // owner-exact destroy on the doomed root must refuse.
                    if vspace_destroy(root) != u64::MAX {
                        print("[LANE09] rollback-probe: residual record destroyed late\n");
                        residual_records += 1;
                    }
                    PROBE_LAST_VSPACE_ROOT.store(usize::MAX, Ordering::Relaxed);
                }
            }
        }
    }

    let destroyed_delta =
        ROLLBACK_VSPACE_DESTROYED.load(Ordering::Relaxed) - destroyed_before;
    let leaked_delta = ROLLBACK_VSPACE_LEAKED.load(Ordering::Relaxed) - leaked_before;
    print("[LANE09] rollback-probe: rollbacks=");
    crate::print_u64(ran);
    print(" pre-vspace-skips=");
    crate::print_u64(pre_vspace_skip);
    print(" unexpected-ok=");
    crate::print_u64(unexpected_ok);
    print(" vspace-destroyed=");
    crate::print_u64(destroyed_delta as u64);
    print(" vspace-leaked=");
    crate::print_u64(leaked_delta as u64);
    print(" residual-records=");
    crate::print_u64(residual_records);
    // PASS needs the full quota-reclamation bound: 18 post-VSpace
    // rollbacks, every one destroyed, none leaked, no late residuals —
    // 18 > 16 proves failed spawns returned every record to the quota.
    if ran == PROBE_ATTEMPTS
        && destroyed_delta == PROBE_ATTEMPTS as usize
        && leaked_delta == 0
        && residual_records == 0
        && unexpected_ok == 0
    {
        print(" verdict=PASS\n");
    } else {
        print(" verdict=FAIL\n");
    }
}

// ─── LANE-09 spawn-pool cycle live probe ────────────────────────────
//
// Feature `lane09-untyped-drain-probe`, QEMU-gated via
// `tools/ci-boot-smoke.ps1 -Markers lane09-untyped-drain -KernelFeatures
// lane09-untyped-drain-probe`.
//
// The lane-09 question, answered live: the slot-19 dedicated spawn
// pool is a monotonic bump allocator BETWEEN resets — does the
// whole-pool reset give the next spawn generation a fresh 4 MiB?
// This probe drives the REAL `spawn_component` — the same function
// `run` and the GCP agent use — on a dedicated row set, reaping every
// row between spawns, until the spawn pool refuses a carve (cycle 1);
// it then issues `SYS_UNTYPED_RESET` with the pool registry-empty and
// runs cycle 2 to prove full capacity returns.
//
//   * `ok` successful spawns land before the FIRST typed
//     `UntypedExhausted` of each phase; from that edge every attempt
//     is `UntypedExhausted` — `post-exhaust-ok` stays 0 (the preflight
//     never lets a doomed carve reach the kernel);
//   * `reap-freed=0`: no single reap returns carved bytes — the shadow
//     watermark is IDENTICAL before and after every reap; bytes come
//     back exactly once, via the whole-pool reset
//     (`cycle-freed=4MiB-on-empty`);
//   * `busy-while-live`: a `SYS_UNTYPED_RESET` issued while a spawned
//     row still owns pool objects is refused typed
//     (`SYS_ERR_UNTYPED_BUSY`), never silently resets;
//   * `pool reset`: after every row is reaped the reset returns 0, the
//     shadow zeroes via `note_reset`, and `free=4MiB` holds again;
//   * `cycle2-ok == cycle1-ok`: the second cycle reaches the SAME
//     spawn count before its own typed edge — identical demand,
//     identical capacity, fresh 4 MiB;
//   * `shadow-exact`: the accumulated `spawn_end_watermark` simulation
//     equals the live shadow across the reset boundary.
//
// Rows carve a TCB on first use then rebind (warm) — the production
// tcb_warm path; the TCB draws slot 23, never the resettable pool.
// The probe ELF is a minimal 2-page PT_LOAD image; DRAIN_HEAP_PAGES
// sizes each spawn's carve so the edge lands inside MAX_CYCLES under
// the QEMU gate's wall-clock bound.
#[cfg(feature = "lane09-untyped-drain-probe")]
static DRAIN_ELF: [u8; 0x3000] = {
    let mut b = [0u8; 0x3000];
    // ELF64 header: x86-64 EXEC, entry 0x400000, phoff=64, one phdr.
    b[0] = 0x7F;
    b[1] = b'E';
    b[2] = b'L';
    b[3] = b'F';
    b[4] = 2; // ELFCLASS64
    b[5] = 1; // ELFDATA2LSB
    b[6] = 1; // EV_CURRENT
    b[16] = 2; // e_type = ET_EXEC
    b[18] = 0x3E; // e_machine = EM_X86_64
    b[20] = 1; // e_version
    b[26] = 0x40; // e_entry = 0x400000 (LE qword)
    b[32] = 64; // e_phoff
    b[52] = 64; // e_ehsize
    b[54] = 56; // e_phentsize
    b[56] = 1; // e_phnum
    // Program header @64: PT_LOAD R+X, file 0x1000..0x3000 -> 0x400000.
    b[64] = 1; // p_type = PT_LOAD
    b[68] = 5; // p_flags = PF_R|PF_X
    b[73] = 0x10; // p_offset = 0x1000
    b[82] = 0x40; // p_vaddr = 0x400000
    b[97] = 0x20; // p_filesz = 0x2000
    b[105] = 0x20; // p_memsz = 0x2000
    b[113] = 0x10; // p_align = 0x1000
    b
};

#[cfg(feature = "lane09-untyped-drain-probe")]
pub fn untyped_drain_probe() {
    const ROWS: u64 = 4;
    // Per-spawn demand is dominated by the fixed drain to the pool
    // edge, not the distribution — a larger heap arm means FEWER spawn
    // cycles (fewer CNode round-trips) for the same carved total, so
    // each edge lands fast enough for the QEMU gate.
    const DRAIN_HEAP_PAGES: u64 = 48; // 192 KiB per spawn
    const MAX_CYCLES: u64 = 40; // hard bound per phase; edge must land inside
    // The post-reap reset retries: the syscall itself drains the
    // deferred-reclaim ring first, so a transient BUSY verdict means
    // residue still settling — a bounded yield loop gives the reaper
    // room without masking a real pin.
    const RESET_ATTEMPTS: u32 = 64;
    // Dedicated root-slot band 1100..1116: clear of dynrows (144..299),
    // the recycle slot 493, agent frame windows (500 + idx*1000), the
    // rollback-probe band (800..1071) and the grant tanks (491/492).
    let slot = |row: u64, which: u64| 1100 + row * 4 + which;
    const RECYCLE: u64 = 1116;

    let image_pages: u64 = match elfplan::ElfImage::parse(&DRAIN_ELF, USER_SPACE_LIMIT) {
        Ok(image) => image
            .load_segments()
            .map(|seg| seg.page_count() as u64)
            .sum(),
        Err(_) => {
            print("[LANE09] untyped-drain: SKIP (DRAIN_ELF fails elfplan)\n");
            print("[LANE09] untyped-drain: verdict=FAIL\n");
            return;
        }
    };
    let spawn_pages = image_pages + crate::frameut::STACK_PAGES + DRAIN_HEAP_PAGES;

    print("[LANE09] untyped-drain: begin rows=");
    crate::print_u64(ROWS);
    print(" spawn_pages=");
    crate::print_u64(spawn_pages);
    print(" wm=");
    crate::print_u64(crate::frameut::watermark());
    print(" free=");
    crate::print_u64(crate::frameut::free_bytes());
    print("\n");

    let mut warm = [false; ROWS as usize];
    let mut shadow_expect = crate::frameut::watermark();
    let mut ok = [0u64; 2];
    let mut exhausted = [0u64; 2];
    let mut cycles = [0u64; 2];
    let mut other_fail = 0u64;
    let mut post_exhaust_ok = 0u64;
    // Reaps where the watermark DECREASED — must stay 0: only the
    // whole-pool reset returns carved bytes.
    let mut reap_freed = 0u64;
    let mut delete_refused = 0u64;
    let mut busy_refused = 0u64;
    let mut busy_probe_done = false;
    let mut pool_reset = false;

    for phase in 0..2usize {
        let mut saw_edge = false;
        'drain: for cycle in 0..MAX_CYCLES {
            let mut cycle_ok = 0u64;
            for row in 0..ROWS {
                let wm_before = crate::frameut::watermark();
                // Transient spawn faults (TLB-shootdown timeouts on a
                // loaded SMP target) are retried a few times before the
                // row is declared a generic failure. A rolled-back spawn
                // still advanced the kernel watermark — rolled-back
                // objects are revoked, never un-carved — so the shadow
                // is resynced from the kernel after every faulted
                // attempt. UntypedExhausted never retries: the typed
                // edge is the measurement.
                let mut attempt = 0u32;
                let outcome = loop {
                    attempt += 1;
                    match spawn_component(
                        &DRAIN_ELF,
                        slot(row, 0),       // cnode
                        slot(row, 1),       // tcb
                        slot(row, 2),       // endpoint
                        slot(row, 3),       // scratch
                        RECYCLE,
                        0,
                        DRAIN_HEAP_PAGES,
                        crate::runtime::CPTR_SPAWN_UNTYPED,
                        warm[row as usize],
                        &[],
                    ) {
                        Err(SpawnFail::Failed) if attempt < 4 => {
                            let _ = tcb_suspend(slot(row, 1));
                            let _ = tcb_delete(slot(row, 1));
                            let _ = cnode_revoke(slot(row, 0));
                            let _ = cnode_revoke(slot(row, 1));
                            let _ = cnode_revoke(slot(row, 2));
                            let _ = cnode_revoke(slot(row, 3));
                            warm[row as usize] = false;
                            for _ in 0..64u32 {
                                yield_now();
                            }
                            // The rolled-back attempt still carved —
                            // resync the shadow before the retry so a
                            // retried-then-succeeded spawn can't drift
                            // shadow-exact low.
                            shadow_expect = crate::frameut::watermark();
                        }
                        other => break other,
                    }
                };
                match outcome {
                    Ok(()) => {
                        if saw_edge {
                            post_exhaust_ok += 1;
                        }
                        ok[phase] += 1;
                        cycle_ok += 1;
                        shadow_expect = crate::frameut::spawn_end_watermark(
                            shadow_expect,
                            spawn_pages,
                        )
                        .unwrap_or(shadow_expect);
                        // LIVE-CHILD GATE PROOF (phase 0 only): this
                        // row's CNode/endpoint/scratch/frames are all
                        // live pool children right now — the reset
                        // MUST refuse typed-busy, never silently zero
                        // the pool under a live generation.
                        if phase == 0 && !busy_probe_done {
                            busy_probe_done = true;
                            let rc = crate::runtime::untyped_reset(
                                crate::runtime::CPTR_SPAWN_UNTYPED,
                            );
                            match crate::frameut::reset_verdict(rc) {
                                crate::frameut::ResetVerdict::Busy => {
                                    busy_refused += 1;
                                    print("[LANE09] pool reset: busy-while-live (expected)\n");
                                }
                                _ => {
                                    print("[LANE09] pool reset: UNEXPECTED rc while live=");
                                    crate::print_u64(rc);
                                    print("\n");
                                }
                            }
                        }
                        // Reap like production: kill is SYS_TCB_DELETE
                        // with a bounded yield retry (tcb_delete_reap's
                        // bound) — the transient 'owns a core switch
                        // slot' refusal resolves once the child's
                        // zero-page #PF parks it. A persistent refusal
                        // retires the row honestly.
                        let mut deleted = false;
                        for _ in 0..8192u32 {
                            if tcb_delete(slot(row, 1)) != u64::MAX {
                                deleted = true;
                                break;
                            }
                            yield_now();
                        }
                        if !deleted {
                            delete_refused += 1;
                            warm[row as usize] = false;
                        } else {
                            warm[row as usize] = true;
                        }
                        let _ = cnode_revoke(slot(row, 0));
                        let _ = cnode_revoke(slot(row, 2));
                        let _ = cnode_revoke(slot(row, 3));
                        if crate::frameut::watermark() < wm_before {
                            reap_freed += 1;
                        }
                    }
                    Err(SpawnFail::UntypedExhausted) => {
                        exhausted[phase] += 1;
                        saw_edge = true;
                    }
                    Err(SpawnFail::Failed) => {
                        print("[LANE09] untyped-drain: generic failure row=");
                        crate::print_u64(row);
                        print(" cycle=");
                        crate::print_u64(cycle);
                        print(" phase=");
                        crate::print_u64(phase as u64);
                        print("\n");
                        other_fail += 1;
                        // Sweep anything half-built so the row's slots
                        // are clean for the next cycle.
                        let _ = tcb_suspend(slot(row, 1));
                        let _ = tcb_delete(slot(row, 1));
                        let _ = cnode_revoke(slot(row, 0));
                        let _ = cnode_revoke(slot(row, 1));
                        let _ = cnode_revoke(slot(row, 2));
                        let _ = cnode_revoke(slot(row, 3));
                        warm[row as usize] = false;
                        // The failed spawn's rolled-back objects are
                        // revoked but stay carved — resync the shadow
                        // to the kernel watermark so shadow-exact stays
                        // honest instead of under-reporting.
                        shadow_expect = crate::frameut::watermark();
                    }
                }
                // Once every row on a post-edge cycle refused, the
                // pool state for this phase is settled.
                if saw_edge && cycle_ok == 0 && row == ROWS - 1 {
                    break 'drain;
                }
            }
            cycles[phase] = cycle + 1;
        }

        if phase == 0 {
            // Every spawned row is reaped — the pool must now be
            // registry-empty and the whole-pool reset must land.
            print("[LANE09] untyped-drain: cycle1 ok=");
            crate::print_u64(ok[0]);
            print(" exhausted=");
            crate::print_u64(exhausted[0]);
            print(" pre-reset wm=");
            crate::print_u64(crate::frameut::watermark());
            print(" pre-reset free=");
            crate::print_u64(crate::frameut::free_bytes());
            print(" want-free=4MiB\n");

            let mut reset_rc = u64::MAX;
            for _ in 0..RESET_ATTEMPTS {
                reset_rc = crate::runtime::untyped_reset(
                    crate::runtime::CPTR_SPAWN_UNTYPED,
                );
                if reset_rc == 0 {
                    break;
                }
                yield_now();
            }
            match crate::frameut::reset_verdict(reset_rc) {
                crate::frameut::ResetVerdict::Reset => {
                    crate::frameut::note_reset();
                    pool_reset = true;
                    print("[LANE09] pool reset free=4MiB bytes=");
                    crate::print_u64(crate::frameut::free_bytes());
                    print("\n");
                }
                crate::frameut::ResetVerdict::Busy => {
                    print("[LANE09] pool reset FAILED: still busy after drain\n");
                }
                crate::frameut::ResetVerdict::Refused => {
                    print("[LANE09] pool reset FAILED: refused rc=");
                    crate::print_u64(reset_rc);
                    print("\n");
                }
            }
            // The shadow reset is the source of truth for phase 2 —
            // a failed reset leaves shadow_expect where it was, and
            // the phase-2 spawns then exhaust immediately (FAIL).
            shadow_expect = crate::frameut::watermark();
        }
    }

    let wm_end = crate::frameut::watermark();
    print("[LANE09] untyped-drain: cycles=");
    crate::print_u64(cycles[0]);
    print("/");
    crate::print_u64(cycles[1]);
    print(" ok=");
    crate::print_u64(ok[0]);
    print("/");
    crate::print_u64(ok[1]);
    print(" exhausted=");
    crate::print_u64(exhausted[0]);
    print("/");
    crate::print_u64(exhausted[1]);
    print(" other-fail=");
    crate::print_u64(other_fail);
    print(" post-exhaust-ok=");
    crate::print_u64(post_exhaust_ok);
    print(" delete-refused=");
    crate::print_u64(delete_refused);
    print(" reap-freed=");
    crate::print_u64(reap_freed);
    if pool_reset {
        // Honest terminology: no single reap returns carved bytes —
        // capacity returns exactly once, as the whole-pool reset.
        print(" cycle-freed=4MiB-on-empty");
    }
    print(" busy-refused=");
    crate::print_u64(busy_refused);
    print(" pool-reset=");
    crate::print_u64(u64::from(pool_reset));
    print(" wm-end=");
    crate::print_u64(wm_end);
    print(" shadow-expect=");
    crate::print_u64(shadow_expect);
    print(" free=");
    crate::print_u64(crate::frameut::free_bytes());
    // PASS: both cycles landed spawns, each hit the typed edge and
    // held, the reset refused exactly once while live then succeeded
    // on the empty pool, cycle 2 restored FULL capacity, no reap
    // returned a byte outside the reset, and the shadow tracked
    // reality exactly across the boundary.
    if ok[0] >= 1
        && ok[1] == ok[0]
        && exhausted[0] >= 1
        && exhausted[1] >= 1
        && post_exhaust_ok == 0
        && other_fail == 0
        && reap_freed == 0
        && delete_refused == 0
        && busy_refused == 1
        && pool_reset
        && wm_end == shadow_expect
    {
        print(" verdict=PASS\n");
    } else {
        print(" verdict=FAIL\n");
    }
}
