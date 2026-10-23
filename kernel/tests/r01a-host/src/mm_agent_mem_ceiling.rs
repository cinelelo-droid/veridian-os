//! LANE-09 (memory-mm) — MAP_ANON flag-namespace parity + agent-memory
//! grant-tank ceiling audit.
//!
//! Three defects this module pins:
//!
//! 1. **`SYS_VSPACE_MAP_ANON` unknown-flag hole.** The dev-gated arm
//!    (`vspace-map-anon` feature) decoded `map_flags` by testing only the
//!    WRITE and EXEC bits — every other bit was silently ignored, while
//!    `SYS_FRAME_MAP`/`SYS_VSPACE_MAP_FRAME` reject `map_flags &
//!    !FRAME_MAP_KNOWN_BITS` via `decode_frame_page_flags`. The arm now
//!    applies the same known-bits rejection. `FRAME_MAP_WC` is accepted
//!    (a known bit in the shared flag namespace) but is inert for
//!    anonymous RAM pages — the MMIO/PAT path only exists under
//!    `SYS_VSPACE_MAP_FRAME`.
//!
//! 2. **Grant-tank / pool ceiling behavior.** The ADR-0005 grant model
//!    banks one frame cap per provisioned page into two 4096-slot
//!    holding CNodes (`AGENT_MEM_TANK_CAPACITY` = 8192 slots = 32 MiB)
//!    drawn from five 4 MiB agent-memory untypeds (`AGENT_MEM_TOTAL_PAGES`
//!    = 5120 = 20 MiB). `check_agent_memory_budget` in
//!    `init/src/loader.rs` must refuse a request that exceeds EITHER
//!    bound before any state mutates, the cursors must advance only after
//!    the consuming syscall succeeds, and the per-page loop must never
//!    panic-index the slot tables at the ceiling — init's panic handler
//!    is a silent `loop {}`, so an out-of-range index would hang boot
//!    with no marker.
//!
//! 3. **Spawn-gate interaction (apex 29dab76 regression).** The
//!    spawn-gate rewrite charged `AgentKind::VfsServer` a
//!    `VISION_HEAP_SIZE` grant (512 pages) — re-introducing the exact
//!    failure 8aabe1d's exemption removed: on the full initramfs the llm
//!    grant (4096 heap + 12 worker-stack pages) plus vision (512) leaves
//!    500 of 5120 pool pages, so charging vfs 512 makes its spawn a
//!    guaranteed skip, and the storage profile never sees
//!    `[VFS] alive`. The exemption is restored: the probe must charge
//!    only what the kind actually provisions.
//!
//! Production sources are pinned by text so the mirrors cannot drift;
//! arithmetic mirrors exercise the ceiling behavior itself.
//! Software-model evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn read_src(rel: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/../../../{}",
            env!("CARGO_MANIFEST_DIR"),
            rel
        ))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
        .replace("\r\n", "\n")
    }

    // ── Mirror constants (twin of init/src/loader.rs + shared ABI) ────────
    const SOURCE_PAGES: usize = 1024; // AGENT_MEM_SOURCE_PAGES (4 MiB / 4 KiB)
    const SOURCES: usize = 5; // AGENT_MEM_UNTYPED_SLOTS.len() = [24,25,26,27,28]
    const TOTAL_PAGES: usize = SOURCE_PAGES * SOURCES; // 5120
    const TANK_SLOTS: usize = 2; // AGENT_MEM_TANK_SLOTS = [491, 492]
    const TANK_CAPACITY: usize = 4096 * TANK_SLOTS; // 8192

    // Flag bits — twin of kernel abi.rs / shared syscall_abi.rs.
    const FRAME_MAP_WRITE: u64 = 1 << 0;
    const FRAME_MAP_EXEC: u64 = 1 << 1;
    const FRAME_MAP_WC: u64 = 1 << 2;
    const FRAME_MAP_KNOWN_BITS: u64 = FRAME_MAP_WRITE | FRAME_MAP_EXEC | FRAME_MAP_WC;

    // ── 1. MAP_ANON flag-namespace parity ──────────────────────────────────

    /// Mirror of the post-fix flag decode in the MAP_ANON arm: unknown
    /// bits reject BEFORE any page work; WRITE/EXEC select the PTE bits;
    /// W^X still rejects; WC is a known bit (accepted, inert for RAM).
    fn model_anon_flags(map_flags: u64) -> Result<bool, &'static str> {
        if (map_flags & !FRAME_MAP_KNOWN_BITS) != 0 {
            return Err("unknown map_flags bits");
        }
        let writable = (map_flags & FRAME_MAP_WRITE) != 0;
        let exec = (map_flags & FRAME_MAP_EXEC) != 0;
        if exec && writable {
            return Err("W^X");
        }
        Ok(exec)
    }

    #[test]
    fn anon_flags_reject_unknown_bits() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Every bit above the known namespace must reject — the pre-fix
        // arm silently ignored all of them.
        for bit in 3..64 {
            let flags = 1u64 << bit;
            assert_eq!(
                model_anon_flags(flags),
                Err("unknown map_flags bits"),
                "bit {bit} must reject, not be silently ignored"
            );
        }
        assert_eq!(
            model_anon_flags(u64::MAX),
            Err("unknown map_flags bits"),
            "all-ones flags must reject"
        );
        // All known bits accepted (WC alone is fine — inert on this path).
        assert_eq!(model_anon_flags(0), Ok(false));
        assert_eq!(model_anon_flags(FRAME_MAP_WRITE), Ok(false));
        assert_eq!(model_anon_flags(FRAME_MAP_EXEC), Ok(true));
        assert_eq!(model_anon_flags(FRAME_MAP_WC), Ok(false));
        // W^X preserved.
        assert_eq!(
            model_anon_flags(FRAME_MAP_WRITE | FRAME_MAP_EXEC),
            Err("W^X")
        );
    }

    /// Source pin: the production MAP_ANON arm rejects unknown flag bits
    /// via the shared `FRAME_MAP_KNOWN_BITS` constant BEFORE the flag
    /// decode and BEFORE the per-page loop, and stays inside the
    /// `vspace-map-anon` dev gate. `decode_frame_page_flags` keeps its
    /// own identical rejection (the parity contract).
    #[test]
    fn map_anon_known_bits_pinned_by_source() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mod_src = read_src("kernel/src/syscall/mod.rs");

        let arm_start = mod_src
            .find("SYS_VSPACE_MAP_ANON =>")
            .expect("SYS_VSPACE_MAP_ANON arm");
        let arm_end = mod_src[arm_start..]
            .find("SYS_VIRTIO_SETUP_QUEUE =>")
            .map(|i| arm_start + i)
            .expect("next arm");
        let arm = &mod_src[arm_start..arm_end];

        // The gate survives: the body still only compiles under the
        // `vspace-map-anon` dev feature.
        assert!(
            arm.contains("#[cfg(feature = \"vspace-map-anon\")]"),
            "MAP_ANON must stay behind the dev gate"
        );

        // The known-bits rejection exists and precedes both the flag
        // decode and the page loop.
        // NOTE: the arm's mask is stricter than the FRAME_MAP namespace
        // — MAP_ANON_KNOWN_BITS = WRITE|EXEC only; WC is an MMIO
        // attribute anonymous RAM can never honor, so accepting it
        // would silently drop the caller's request.
        let reject = arm
            .find("map_flags & !MAP_ANON_KNOWN_BITS")
            .expect("MAP_ANON must reject unknown map_flags bits");
        let decode = arm
            .find("map_flags & FRAME_MAP_WRITE")
            .expect("flag decode");
        let walk = arm
            .find("for i in 0..num_pages")
            .expect("per-page loop");
        assert!(
            reject < decode && reject < walk,
            "unknown-bits rejection must precede flag decode and the map loop"
        );
        // And the reject is fail-closed: it returns u64::MAX.
        let after = &arm[reject..];
        let ret = after.find("return u64::MAX").expect("reject returns MAX");
        let log = after.find("unknown map_flags bits").expect("reject logs");
        assert!(log < ret, "the rejection must log before returning");

        // Parity anchor: decode_frame_page_flags applies the same check.
        let helpers = read_src("kernel/src/syscall/helpers.rs");
        let body_at = helpers
            .find("fn decode_frame_page_flags")
            .expect("decode_frame_page_flags");
        let body_end = helpers[body_at..]
            .find("\n}")
            .map(|i| body_at + i)
            .expect("fn end");
        let body = &helpers[body_at..body_end];
        assert!(
            body.contains("map_flags & !FRAME_MAP_KNOWN_BITS"),
            "SYS_FRAME_MAP must keep its own known-bits rejection"
        );
        // Shared definitions of the known sets: the frame-map namespace
        // keeps WC (honorable on MMIO paths); the anon mask must stay
        // exactly WRITE|EXEC.
        let abi2 = read_src("kernel/src/syscall/abi.rs");
        assert!(
            abi2.contains(
                "MAP_ANON_KNOWN_BITS: u64 = FRAME_MAP_WRITE | FRAME_MAP_EXEC"
            ),
            "MAP_ANON_KNOWN_BITS must remain exactly WRITE|EXEC (no WC)"
        );
        // One shared definition of the known set.
        let abi = read_src("kernel/src/syscall/abi.rs");
        assert!(
            abi.contains(
                "FRAME_MAP_KNOWN_BITS: u64 = FRAME_MAP_WRITE | FRAME_MAP_EXEC | FRAME_MAP_WC"
            ),
            "FRAME_MAP_KNOWN_BITS must remain WRITE|EXEC|WC"
        );
    }

    // ── 2. Ceiling behavior: budget check + cursor discipline ─────────────

    /// Mirror of `check_agent_memory_budget` + the provision-loop cursor
    /// discipline. `allocated`/`banked` advance only after the consuming
    /// syscall succeeds; `failed` latches on the first mid-loop failure.
    struct GrantModel {
        allocated: usize,
        banked: usize,
        failed: bool,
    }

    impl GrantModel {
        fn new() -> Self {
            GrantModel {
                allocated: 0,
                banked: 0,
                failed: false,
            }
        }

        fn check_budget(&self, pages: usize) -> Result<(), &'static str> {
            // Mirror of the lane07 fix: zero-page consumers (heap-exempt
            // kinds) skip the latch — they hold no pool claim.
            if pages == 0 {
                return Ok(());
            }
            if self.failed {
                return Err("latched");
            }
            if pages > TOTAL_PAGES.saturating_sub(self.allocated) {
                return Err("insufficient agent-memory pages");
            }
            if pages > TANK_CAPACITY.saturating_sub(self.banked) {
                return Err("insufficient agent-memory grant tank capacity");
            }
            Ok(())
        }

        /// Mirror of one `provision_zeroed_region` page step. `fail_at`
        /// injects a mid-loop syscall failure at that step count.
        /// Production only calls it with `pages > 0` — the zero-page
        /// kinds (Registry/VfsServer) never reach the provision loop.
        fn provision(&mut self, pages: usize, fail_at: Option<usize>) -> Result<(), &'static str> {
            assert!(pages > 0, "production never provisions a zero-page region");
            self.check_budget(pages)?;
            self.failed = true; // armed for the whole loop
            for step in 0..pages {
                if fail_at == Some(step) {
                    return Err("mid-loop failure");
                }
                // Retype consumed one pool page; cursor advances on success.
                let src_idx = self.allocated / SOURCE_PAGES;
                assert!(src_idx < SOURCES, "src_idx out of range");
                self.allocated += 1;
                // Banked: cursor advances after the cnode_move succeeds.
                assert!(self.banked < TANK_CAPACITY, "tank cursor overflow");
                self.banked += 1;
            }
            self.failed = false;
            Ok(())
        }
    }

    /// Exact-fit at each ceiling succeeds; one page over rejects with the
    /// right typed error — BEFORE any cursor moves.
    #[test]
    fn ceiling_exact_fit_ok_one_over_rejects() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut m = GrantModel::new();

        // Fill the pool exactly: 5120 pages.
        m.provision(TOTAL_PAGES, None).expect("exact fit");
        assert_eq!(m.allocated, TOTAL_PAGES);
        assert_eq!(m.banked, TOTAL_PAGES);

        // One more page: pool rejects first (it is the tighter bound).
        let allocated_before = m.allocated;
        assert_eq!(
            m.provision(1, None),
            Err("insufficient agent-memory pages")
        );
        assert_eq!(
            m.allocated, allocated_before,
            "a rejected request must not consume pool pages"
        );

        // Tank headroom still exists (8192-5120) but the pool check is
        // evaluated first — pool exhaustion is the binding ceiling.
        let tank_only = GrantModel {
            allocated: 0,
            banked: TANK_CAPACITY,
            failed: false,
        };
        // Pretend the tank is full but the pool is empty: tank rejects.
        assert_eq!(
            tank_only.check_budget(1),
            Err("insufficient agent-memory grant tank capacity"),
            "a full tank must reject even with pool headroom"
        );
    }

    /// Cursor discipline: `src_idx` and the tank index stay in range for
    /// every page while the counters are under the ceilings — the guards
    /// can never trip while `check_budget` holds, and a mid-loop failure
    /// latches `failed` so retries are refused (no silent re-entry into a
    /// half-consumed region).
    #[test]
    fn cursors_stay_in_range_and_failure_latches() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut m = GrantModel::new();

        // Fail mid-way: 100 pages in, the 17th step fails.
        assert_eq!(m.provision(100, Some(16)), Err("mid-loop failure"));
        assert!(m.failed, "failure must latch");
        // The cursor math advanced 16 pages then stopped — everything the
        // failure touched is retained, never retried.
        assert_eq!(m.allocated, 16);
        assert_eq!(m.banked, 16);
        // Any later provision is refused at the latch, before cursors move.
        assert_eq!(m.provision(1, None), Err("latched"));
        assert_eq!(m.allocated, 16);
    }

    /// LANE-07 spawn-after-skip edge: a mid-provision failure latches the
    /// pool for real consumers, but heap-exempt agents (Registry,
    /// VfsServer — `heap_size == 0`, worker-free) carry a zero-page
    /// preflight and must still pass the gate. Without the exemption, a
    /// failed llm/vision heap would cascade-skip vfs_server — which can
    /// never touch the retained slots the latch guards.
    #[test]
    fn zero_page_consumers_survive_the_failure_latch() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut m = GrantModel::new();

        // Latch the pool with a mid-loop failure.
        assert_eq!(m.provision(64, Some(3)), Err("mid-loop failure"));
        assert!(m.failed);

        // Heap-exempt spawn preflights (registry idx 0, vfs idx 4) still
        // pass: zero pages can never touch the retained state.
        assert_eq!(m.check_budget(0), Ok(()));
        assert_eq!(m.check_budget(0), Ok(()));

        // Real consumers remain refused at the latch.
        assert_eq!(m.check_budget(1), Err("latched"));
        assert_eq!(m.provision(1, None), Err("latched"));
        assert_eq!(m.allocated, 3, "no cursor drift under the latch");
    }

    /// Pool is the binding ceiling today: 5120 pool < 8192 tank. The
    /// tank bound is the structural ceiling if the pool ever grows —
    /// both must be probed, neither alone suffices.
    #[test]
    fn pool_is_binding_tank_is_structural() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert!(TOTAL_PAGES < TANK_CAPACITY);
        // Full-pool, empty-tank is impossible (banked <= allocated
        // because the tank cursor only trails the pool cursor), but a
        // model where the tank is the tighter bound still rejects.
        let m = GrantModel {
            allocated: 0,
            banked: TANK_CAPACITY - 10,
            failed: false,
        };
        assert_eq!(
            m.check_budget(11),
            Err("insufficient agent-memory grant tank capacity")
        );
        assert_eq!(m.check_budget(10), Ok(()), "exact tank fit allowed");
    }

    // ── 3. Loader source pins: guards, ordering, vfs exemption ────────────

    /// Source pin for init/src/loader.rs:
    ///
    /// * `check_agent_memory_budget` probes BOTH ceilings
    ///   (`AGENT_MEM_TOTAL_PAGES` and `AGENT_MEM_TANK_CAPACITY`) and emits
    ///   the distinct `AGENT-MEM CEILING` marker on each rejection.
    /// * The per-page loop carries the fail-closed cursor guards
    ///   (`src_idx >= len` and `tank_idx >= CAPACITY`) BEFORE the table
    ///   indexing they protect — an OOB index would hang init silently
    ///   (panic handler = `loop {}`).
    /// * Counters advance only after the consuming syscall:
    ///   `AGENT_MEM_ALLOCATED_PAGES` after the retype success arm,
    ///   `AGENT_MEM_TANK_NEXT` after the `cnode_move` success.
    /// * The `VfsServer` heap exemption is in place in BOTH the
    ///   `heap_size` match and the provisioning guard (the 8aabe1d
    ///   contract the 29dab76 rewrite dropped).
    ///
    /// Mutation criterion: drop either bound check, move a cursor store
    /// above its consuming call, remove a cursor guard, or re-charge
    /// VfsServer a heap — these assertions fail while the mirror tests
    /// still pass.
    #[test]
    fn loader_ceiling_and_vfs_exemption_pinned_by_source() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let loader = read_src("init/src/loader.rs");

        // Both bounds probed in check_agent_memory_budget.
        let fn_at = loader
            .find("fn check_agent_memory_budget")
            .expect("check_agent_memory_budget");
        let fn_end = loader[fn_at..]
            .find("\n}")
            .map(|i| fn_at + i)
            .expect("fn end");
        let check_fn = &loader[fn_at..fn_end];
        // Zero-page requests (heap-exempt kinds) exit BEFORE the
        // AGENT_MEM_FAILED latch — a failed consumer must not
        // cascade-skip a spawn that holds no pool claim (lane07).
        let zero_exempt = check_fn.find("if pages == 0").expect("zero-page exemption");
        let latch = check_fn
            .find("AGENT_MEM_FAILED.load")
            .expect("failure latch");
        assert!(
            zero_exempt < latch,
            "the zero-page exemption must precede the failure latch"
        );
        assert!(
            check_fn.contains("AGENT_MEM_TOTAL_PAGES.saturating_sub(allocated)"),
            "pool bound must gate agent-memory pages"
        );
        assert!(
            check_fn.contains("AGENT_MEM_TANK_CAPACITY.saturating_sub(banked)"),
            "tank bound must gate banked grant caps"
        );
        assert_eq!(
            check_fn.matches("print(\"[loader] AGENT-MEM CEILING:").count(),
            2,
            "each bound rejection must emit its distinct ceiling marker"
        );

        // Provision loop: fail-closed cursor guards precede the indexing.
        let loop_at = loader
            .find("fn provision_zeroed_region")
            .expect("provision_zeroed_region");
        let loop_end = loader[loop_at..]
            .find("\n    AGENT_MEM_FAILED.store(false")
            .map(|i| loop_at + i)
            .expect("loop end");
        let body = &loader[loop_at..loop_end];

        let src_guard = body
            .find("src_idx >= veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.len()")
            .expect("pool cursor guard");
        let src_index = body
            .find("AGENT_MEM_UNTYPED_SLOTS[src_idx]")
            .expect("pool source indexing");
        assert!(
            src_guard < src_index,
            "the pool-cursor guard must precede the slot-table index"
        );

        let tank_guard = body
            .find("tank_idx >= AGENT_MEM_TANK_CAPACITY")
            .expect("tank cursor guard");
        let tank_index = body
            .find("AGENT_MEM_TANK_SLOTS[tank_idx / 4096]")
            .expect("tank indexing");
        assert!(
            tank_guard < tank_index,
            "the tank-cursor guard must precede the tank index"
        );

        // Cursor ordering: allocated advances only after the retype
        // success arm; banked only after the cnode_move success arm.
        let retype = body
            .find("retype_frame_4k_from_into")
            .expect("retype call");
        let retype_err = body[retype..]
            .find("return Err(\"failed to retype agent-memory frame\")")
            .map(|i| retype + i)
            .expect("retype error arm");
        let alloc_store = body
            .find("AGENT_MEM_ALLOCATED_PAGES.store(allocated + 1")
            .expect("pool cursor store");
        assert!(
            retype < retype_err && retype_err < alloc_store,
            "allocated must advance only after the retype succeeded"
        );
        let mv = body.find("cnode_move").expect("cnode_move call");
        let mv_err = body[mv..]
            .find("return Err(\"failed to bank agent-memory grant cap\")")
            .map(|i| mv + i)
            .expect("cnode_move error arm");
        let bank_store = body
            .find("AGENT_MEM_TANK_NEXT.store(tank_idx + 1")
            .expect("tank cursor store");
        assert!(
            mv < mv_err && mv_err < bank_store,
            "banked must advance only after the cnode_move succeeded"
        );

        // spawn_agent preflight probes the same budget BEFORE vspace
        // creation — a budget-short spawn never allocates objects.
        let spawn_at = loader.find("pub fn spawn_agent").expect("spawn_agent");
        let spawn = &loader[spawn_at..];
        let preflight = spawn
            .find("check_agent_memory_budget((heap_size / 4096) as usize + worker_pages)")
            .expect("spawn preflight must count heap + worker pages");
        let vspace = spawn.find("vspace_create()").expect("vspace_create");
        assert!(
            preflight < vspace,
            "budget preflight must precede object creation"
        );

        // VfsServer heap exemption — both sites (8aabe1d, regressed by
        // 29dab76, restored here). If either is lost the probe charges
        // vfs 512 pages the pool cannot spare and its spawn can never
        // land on the full initramfs.
        assert!(
            spawn.contains("AgentKind::Registry | AgentKind::VfsServer => 0"),
            "VfsServer must be heap-exempt in the heap_size match"
        );
        assert!(
            spawn.contains(
                "agent_kind != AgentKind::Registry && agent_kind != AgentKind::VfsServer"
            ),
            "VfsServer must be exempt in the provision guard"
        );
    }

    /// Arithmetic pin for the exemption rationale: the default full
    /// profile demand exceeds the pool by exactly the pages vfs would be
    /// wrongly charged — the exemption is what lets it spawn.
    #[test]
    fn default_profile_demand_arithmetic() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        const LLM_HEAP_PAGES: usize = (16 * 1024 * 1024 / 4096) as usize; // 4096
        const VISION_HEAP_PAGES: usize = (2 * 1024 * 1024 / 4096) as usize; // 512
        const WORKER_PAGES: usize = 3 * (0x4000 / 4096); // 3 workers * 4 pages = 12

        let used = LLM_HEAP_PAGES + WORKER_PAGES + VISION_HEAP_PAGES; // 4620
        assert_eq!(used, 4620);
        assert!(used < TOTAL_PAGES, "llm+vision must fit the pool");
        // VfsServer charged a heap would overflow the pool by 12 pages.
        assert!(
            used + VISION_HEAP_PAGES > TOTAL_PAGES,
            "charging vfs a heap guarantees its spawn is skipped"
        );
    }

    // ── 4. Loader-image pool (bootstrap-untyped exhaustion fix) ───────────
    //
    // The residual `[init-tx] echo rodata frame retype failed` traced to
    // the 4 MiB bootstrap untyped (root slot 1) running dry: agent ELF
    // images (registry 272 + llm 339 + vision 301 pages), stacks, scratch
    // and safetensors frames were all charged to it alongside every small
    // kernel object and the whole init-tx validation gauntlet. Verdict:
    // BUDGET, not a leak — the untyped watermark is monotonic by design
    // (memory returns only on full-untyped revoke) and `mem` telemetry
    // allocates nothing (it reads a pre-mapped kernel telemetry page); the
    // failure simply interleaved with `mem` output on the serial console.
    //
    // The fix splits the pools: agent images/stacks/scratch/safetensors
    // come from two new dedicated 4 MiB untypeds
    // (`AGENT_IMAGE_UNTYPED_SLOTS = [29, 31]`, allocated by the kernel in
    // `create_root_cspace` for SystemManager roots), and the embedded
    // registry/echo payload copies move onto the frame-heavy validation
    // untyped (slot 23). The bootstrap untyped is left holding small
    // kernel objects only (~10% of its budget).

    // ── Mirror constants (twin of init/src/loader.rs + shared ABI) ───────
    const IMG_SOURCE_PAGES: usize = 1024; // AGENT_IMG_SOURCE_PAGES
    const IMG_SOURCES: usize = 2; // AGENT_IMAGE_UNTYPED_SLOTS.len() = [29, 31]
    const IMG_TOTAL_PAGES: usize = IMG_SOURCE_PAGES * IMG_SOURCES; // 2048

    /// Mirror of `check_agent_image_budget` + `retype_agent_image_frame`:
    /// the pool cursor selects the source and advances only after the
    /// consuming retype succeeds.
    struct ImageModel {
        allocated: usize,
        // Sources are 1024-page untypeds; track each source's watermark so
        // a retype into a full source fails like the real syscall does.
        source_watermarks: [usize; IMG_SOURCES],
    }

    impl ImageModel {
        fn new() -> Self {
            ImageModel {
                allocated: 0,
                source_watermarks: [0; IMG_SOURCES],
            }
        }

        fn check_budget(&self, pages: usize) -> Result<(), &'static str> {
            if pages > IMG_TOTAL_PAGES.saturating_sub(self.allocated) {
                return Err("insufficient agent-image pages");
            }
            Ok(())
        }

        /// Mirror of one `retype_agent_image_frame` call. `fail_retype`
        /// injects a source-exhausted retype (the source untyped is full
        /// even though the counter thinks a page is free — impossible when
        /// the cursor is honest, kept here to prove the counter never
        /// desynchronises on failure).
        fn retype_frame(&mut self) -> Result<(), &'static str> {
            let src_idx = self.allocated / IMG_SOURCE_PAGES;
            if src_idx >= IMG_SOURCES {
                return Err("pool source cursor out of range");
            }
            if self.source_watermarks[src_idx] >= IMG_SOURCE_PAGES {
                return Err("retype failed");
            }
            self.source_watermarks[src_idx] += 1;
            self.allocated += 1;
            Ok(())
        }
    }

    /// Exact fit at 2048 pages succeeds across the source boundary; one
    /// page over rejects at the preflight — before the cursor moves.
    #[test]
    fn image_pool_exact_fit_boundary_and_overflow() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut m = ImageModel::new();
        m.check_budget(IMG_TOTAL_PAGES).expect("exact fit preflight");
        for i in 0..IMG_TOTAL_PAGES {
            m.retype_frame().expect("page must retype");
            // At the boundary the cursor crosses to the next source.
            if i + 1 == IMG_SOURCE_PAGES {
                assert_eq!(m.allocated / IMG_SOURCE_PAGES, 1);
            }
        }
        assert_eq!(m.allocated, IMG_TOTAL_PAGES);
        assert_eq!(m.source_watermarks, [IMG_SOURCE_PAGES; IMG_SOURCES]);
        // One more page: preflight rejects first, and a raw retype hits
        // the cursor guard — both fail closed, cursor unmoved.
        assert_eq!(
            m.check_budget(1),
            Err("insufficient agent-image pages")
        );
        assert_eq!(
            m.retype_frame(),
            Err("pool source cursor out of range")
        );
        assert_eq!(m.allocated, IMG_TOTAL_PAGES);
    }

    /// Default-profile demand math: the image pool must hold the three
    /// agent images + stacks + scratch + safetensors with ~55% headroom,
    /// and those frames must no longer touch the bootstrap untyped's
    /// 4 MiB (which retains small kernel objects only).
    #[test]
    fn image_pool_covers_default_profile() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Measured PT_LOAD page counts from the debug initramfs ELFs
        // (target/*.elf, 2026-09 build): registry 272, llm 339, vision 301.
        const REGISTRY_IMG: usize = 272;
        const LLM_IMG: usize = 339;
        const VISION_IMG: usize = 301;
        const PER_AGENT: usize = 4 /* stack */ + 1 /* scratch */;
        let demand = REGISTRY_IMG + LLM_IMG + VISION_IMG + 3 * PER_AGENT + 1 /* safetensors */;
        assert_eq!(demand, 928, "default-profile image demand");
        assert!(
            demand <= IMG_TOTAL_PAGES,
            "image pool must hold the default profile"
        );
        // >2x headroom absorbs storage-profile vfs+virtio images.
        assert!(
            demand * 2 <= IMG_TOTAL_PAGES + IMG_SOURCE_PAGES,
            "two default profiles' worth must fit with margin"
        );
        // And crucially: 928 pages alone would have consumed 90% of the
        // bootstrap untyped — that is the exhaustion being fixed.
        assert!(demand > 1024 - 200, "demand alone nearly filled bootstrap");
    }

    /// Source pin for init/src/loader.rs:
    ///
    /// * `AGENT_IMG_TOTAL_PAGES` is derived from the shared
    ///   `AGENT_IMAGE_UNTYPED_SLOTS` table (never a hand-maintained count).
    /// * `check_agent_image_budget` probes the pool bound and emits the
    ///   `AGENT-IMG CEILING` marker on rejection.
    /// * `retype_agent_image_frame` carries the fail-closed cursor guard
    ///   BEFORE the slot-table index, and `AGENT_IMG_ALLOCATED_PAGES`
    ///   advances only after the retype success arm.
    /// * Every loader frame site routes through the image pool — no
    ///   `retype_frame_4k_into` (bootstrap) call remains in loader.rs.
    /// * Both spawns preflight `check_agent_image_budget` before
    ///   `vspace_create` — a budget-short spawn allocates nothing.
    #[test]
    fn loader_image_pool_pinned_by_source() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let loader = read_src("init/src/loader.rs");

        // Pool derived from the shared slot table.
        assert!(
            loader.contains(
                "AGENT_IMG_SOURCE_PAGES * veridian_shared::syscall_abi::AGENT_IMAGE_UNTYPED_SLOTS.len()"
            ),
            "image-pool total must derive from the shared slot table"
        );

        // Budget probe + marker.
        let chk_at = loader
            .find("fn check_agent_image_budget")
            .expect("check_agent_image_budget");
        let chk_end = loader[chk_at..]
            .find("\n}")
            .map(|i| chk_at + i)
            .expect("fn end");
        let chk = &loader[chk_at..chk_end];
        assert!(
            chk.contains("AGENT_IMG_TOTAL_PAGES.saturating_sub(allocated)"),
            "image-pool bound must gate image pages"
        );
        assert!(
            chk.contains("[loader] AGENT-IMG CEILING: image untyped pool exhausted"),
            "pool rejection must emit the ceiling marker"
        );

        // Cursor guard precedes indexing; counter stores after success.
        let rt_at = loader
            .find("fn retype_agent_image_frame")
            .expect("retype_agent_image_frame");
        let rt_end = loader[rt_at..]
            .find("\n}")
            .map(|i| rt_at + i)
            .expect("fn end");
        let rt = &loader[rt_at..rt_end];
        let guard = rt
            .find("src_idx >= veridian_shared::syscall_abi::AGENT_IMAGE_UNTYPED_SLOTS.len()")
            .expect("cursor guard");
        let index = rt
            .find("AGENT_IMAGE_UNTYPED_SLOTS[src_idx]")
            .expect("source indexing");
        assert!(guard < index, "cursor guard must precede slot indexing");
        let retype = rt.find("retype_frame_4k_from_into").expect("retype call");
        let store = rt
            .find("AGENT_IMG_ALLOCATED_PAGES.store(allocated + 1")
            .expect("cursor store");
        assert!(
            retype < store,
            "allocated must advance only after the retype succeeded"
        );

        // No bootstrap-sourced frame retype survives in the loader — every
        // image/stack/scratch/safetensors frame goes through the pool.
        assert!(
            !loader.contains("retype_frame_4k_into("),
            "loader must not retype frames from the bootstrap untyped"
        );
        // Sanity: the pool helper is actually wired at every site
        // (map_elf_image, 3x stack loops, scratch, safetensors = 6 sites —
        // the net claimer's stack loop is the sixth).
        assert_eq!(
            loader.matches("retype_agent_image_frame(").count(),
            7, // 6 call sites + 1 definition line
            "every loader frame site must use the image pool"
        );

        // Preflights precede object creation in both spawn paths.
        let spawn_at = loader.find("pub fn spawn_agent").expect("spawn_agent");
        let spawn = &loader[spawn_at..];
        let img_preflight = spawn
            .find("check_agent_image_budget(")
            .expect("spawn_agent must preflight the image pool");
        let vspace = spawn.find("vspace_create()").expect("vspace_create");
        assert!(
            img_preflight < vspace,
            "image-pool preflight must precede object creation"
        );
        let drv_at = loader
            .find("pub fn spawn_virtio_driver")
            .expect("spawn_virtio_driver");
        let drv = &loader[drv_at..];
        let drv_preflight = drv
            .find("check_agent_image_budget(")
            .expect("spawn_virtio_driver must preflight the image pool");
        let drv_vspace = drv.find("vspace_create()").expect("vspace_create");
        assert!(
            drv_preflight < drv_vspace,
            "driver image preflight must precede object creation"
        );
        // Same pin for the net claimer path (lane-08 round-5).
        let net_at = loader
            .find("pub fn spawn_net_claimer")
            .expect("spawn_net_claimer");
        let net = &loader[net_at..];
        let net_preflight = net
            .find("check_agent_image_budget(")
            .expect("spawn_net_claimer must preflight the image pool");
        let net_vspace = net.find("vspace_create()").expect("vspace_create");
        assert!(
            net_preflight < net_vspace,
            "net claimer image preflight must precede object creation"
        );
    }

    /// Source pin for init/src/main.rs: the embedded registry/echo payload
    /// copies in `validate_multi_process` and `setup_r01b3_echo_service`
    /// draw from the frame-heavy validation untyped via
    /// `retype_phase6_frame`, never the bootstrap untyped.
    #[test]
    fn embedded_service_frames_use_frame_untyped() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let main = read_src("init/src/main.rs");

        for f in ["fn validate_multi_process", "fn setup_r01b3_echo_service"] {
            let at = main.find(f).expect(f);
            // The function bodies end at the next top-level `fn`.
            let end = main[at + f.len()..]
                .find("\nfn ")
                .map(|i| at + f.len() + i)
                .expect("next fn");
            let body = &main[at..end];
            assert!(
                !body.contains("retype_frame_4k_into("),
                "{f} must not retype frames from the bootstrap untyped"
            );
            assert!(
                body.contains("retype_phase6_frame("),
                "{f} must draw payload frames from the frame untyped"
            );
        }

        // The phase-6 helper is pinned to the frame-untyped slot.
        let helper_at = main
            .find("fn retype_phase6_frame")
            .expect("retype_phase6_frame");
        let helper = &main[helper_at..helper_at + 200];
        assert!(
            helper.contains("CPTR_FRAME_UNTYPED"),
            "phase-6 helper must source the dedicated frame untyped (slot 23)"
        );
    }

    /// Source pin for the kernel bootstrap: `create_root_cspace` allocates
    /// a buddy-safe order-10 untyped for every `AGENT_IMAGE_UNTYPED_SLOTS`
    /// entry (SystemManager profile only), and the shared table pins the
    /// exact wire slots [29, 31] — disjoint from the bootstrap (1), MMIO
    /// (20), framebuffer (21), frame pool (23), agent-mem pool (24-28) and
    /// policy (30) assignments.
    #[test]
    fn agent_image_untypeds_pinned_by_source() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let space = read_src("kernel/src/cap/space.rs");
        let shared = read_src("shared/src/syscall_abi.rs");

        assert!(
            shared.contains("AGENT_IMAGE_UNTYPED_SLOTS: [u64; 2] = [29, 31]"),
            "shared ABI must pin image-pool slots [29, 31]"
        );

        let create_at = space
            .find("fn create_root_cspace")
            .expect("create_root_cspace");
        // Scan the function body (up to the next `pub(crate) fn`).
        let body_end = space[create_at..]
            .find("\n    pub(crate) fn")
            .map(|i| create_at + i)
            .expect("fn end");
        let body = &space[create_at..body_end];
        assert!(
            body.contains("AGENT_IMAGE_UNTYPED_SLOTS.iter()"),
            "kernel must allocate every image-pool untyped"
        );
        // Same buddy-safe order as the other pools (order-10 = 4 MiB).
        let img_loop = body
            .find("AGENT_IMAGE_UNTYPED_SLOTS.iter()")
            .expect("image pool loop");
        let tail = &body[img_loop..];
        assert!(
            tail.contains("FRAME_UNTYPED_ORDER"),
            "image-pool untypeds must use the 4 MiB buddy-safe order"
        );
    }

    // ── Lane-07 QEMU finding: spawn-path mint rights must be in-mask ─────
    //
    // Serial evidence (target/ci/lane07-default): SYS_CNODE_MINT rejected
    // `rights = 0xFFFF_FFFF` — "rights value has unknown bits" — which
    // wedged REGISTRY at the scratch-frame mint and cascade-skipped
    // llm/vision ("registry not spawned"). Pre-gate kernels clamped
    // `r10 as u32` through `CapRights::from_bits`, so the all-ones word
    // silently meant ALL; the unknown-bits gate now refuses it BEFORE the
    // clamp. Every spawn-path mint must spell its mask with the shared
    // CapRights constants — never an all-ones literal.
    #[test]
    fn spawn_path_mint_rights_stay_in_mask() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        const CAP_RIGHT_ALL: u64 = 0x1F; // twin of shared CAP_RIGHT_ALL

        // Kernel-side pin: the SYS_CNODE_MINT arm really does reject
        // out-of-mask bits before resolving the root — the gate this
        // finding depends on.
        let mod_src = read_src("kernel/src/syscall/mod.rs");
        let mint_arm = mod_src
            .find("SYS_CNODE_MINT =>")
            .expect("SYS_CNODE_MINT arm");
        let arm_body = &mod_src[mint_arm..mint_arm + 3500];
        let gate = arm_body
            .find("CapRights::ALL.bits()")
            .expect("unknown-rights-bits gate must exist in the mint arm");
        let root_resolve = arm_body
            .find("current_cspace_root()")
            .expect("mint arm resolves the caller root");
        assert!(
            gate < root_resolve,
            "rights-mask gate must precede root resolution"
        );

        // Init-side pin: no cnode_mint call site may pass an all-ones
        // literal as the rights argument. Slice each call's argument list
        // and check any 0xFFFF token inside it is in-mask.
        let loader = read_src("init/src/loader.rs");
        let mut cursor = 0usize;
        let mut checked = 0usize;
        while let Some(rel) = loader[cursor..].find("cnode_mint(") {
            let call = cursor + rel + "cnode_mint(".len();
            let end = loader[call..]
                .find(')')
                .map(|e| call + e)
                .expect("cnode_mint call terminates");
            let args = &loader[call..end];
            for tok in args.split(',') {
                let tok = tok.trim();
                if let Some(hex) = tok.strip_prefix("0x") {
                    if let Ok(v) = u64::from_str_radix(hex.trim_end_matches(|c: char| c == '_' || c == 'u'), 16) {
                        assert!(
                            v & !CAP_RIGHT_ALL == 0,
                            "cnode_mint rights literal {tok} ({v:#x}) has bits outside CAP_RIGHT_ALL"
                        );
                    }
                }
            }
            checked += 1;
            cursor = end;
        }
        assert!(checked >= 5, "expected to audit every spawn-path mint");

        // And the specific regression site spells CapRights::ALL.
        let scratch = loader
            .find("CHILD_CSPACE_SCRATCH_FRAME_SLOT,")
            .expect("scratch-frame mint call");
        let scratch_args = &loader[scratch..scratch + 400];
        assert!(
            scratch_args.contains("CapRights::"),
            "scratch-frame mint must spell shared CapRights constants"
        );
        assert!(
            !scratch_args.contains("0xFFFF"),
            "scratch-frame mint must not use all-ones rights literal"
        );
    }

    // ── Lane-07 QEMU finding: registry gate must absorb transient call
    //    refusal ───────────────────────────────────────────────────────
    //
    // Storage-profile serial (target/ci/lane07-storage): with the
    // registry live and answering, the virtio_blk_driver gate's
    // reg_lookup_call returned u64::MAX on "SYS_CALL: stale receiver
    // frame" — the receiver was popped mid-rearm before its syscall
    // frame was saved; the kernel requeues it and the refusal is
    // transient by contract ("u64::MAX when the call itself failed").
    // require_registry must retry a bounded number of times (yielding so
    // the requeued receiver can run on single-CPU guests) before it may
    // classify the registry as down — the one-shot check skipped both
    // driver and vfs on a healthy registry.
    #[test]
    fn require_registry_retries_transient_call_refusal() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let main = read_src("init/src/main.rs");
        let f = main
            .find("fn require_registry(")
            .expect("require_registry exists");
        let body = &main[f..f + 3500];

        // Bounded retry exists and terminates: an attempts counter
        // increments inside a `loop` and still returns the failure.
        assert!(body.contains("loop {"), "gate must loop to retry");
        let attempts = body.find("attempts += 1").expect("retry counter");
        let bail = body
            .find("return Err(\"registry lookup failed\")")
            .expect("bounded bail-out");
        assert!(attempts < bail, "retry counter precedes the bail");
        assert!(
            body.contains("spin_loop"),
            "retries must pace themselves (bounded spin; the stale receiver is BlockedOnReceive so yields cannot unstall it)"
        );
        // Timeouts: since 6dff71055 ("bound the remaining transient
        // windows") a timeout means "live but late" (a dead endpoint
        // answers PEER_DEAD) and is retried — but on its OWN bounded
        // counter, separate from the transient-refusal counter, and it
        // must still terminate with a typed error.
        let timeout = body
            .find("SYS_ERR_IPC_TIMEOUT => {")
            .expect("timeout arm exists");
        let t_bump = body[timeout..]
            .find("timeouts += 1")
            .map(|o| timeout + o)
            .expect("timeout retries are counted");
        let t_bail = body[timeout..]
            .find("return Err(\"registry lookup timed out\")")
            .map(|o| timeout + o)
            .expect("bounded timeout bail-out");
        assert!(t_bump < t_bail, "timeout counter precedes its bail");
        assert!(
            body[timeout..t_bail].contains("timeouts >= "),
            "timeout retries must be bounded"
        );
        assert!(
            timeout < attempts && t_bail < attempts,
            "timeout arm must not share the transient-refusal counter"
        );
        // Success still marks registry_up exactly once.
        assert!(body.contains("registry up"), "up marker preserved");
    }
}
