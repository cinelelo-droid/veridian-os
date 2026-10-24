//! Lane-09 r4 `mem` observability — host coverage for the three data
//! planes the verb renders:
//!
//!   1. **The shared telemetry page ABI.** `shared/src/syscall_abi.rs`
//!      is mounted verbatim — the `TelemetryData` asserted here is the
//!      same layout the kernel publisher and the ring-3 `mem` reader
//!      compile, so the pin is the append-only / one-page contract,
//!      not a mirror that could drift.
//!   2. **The kernel publish path.** The production `BuddyAllocator`
//!      (mm_s7a `#[path]` mount) republishes on every mutating op;
//!      the host `crate::syscall::record_pmm_snapshot` stub captures
//!      each publish into a thread-local cell, so this suite asserts
//!      snapshot contents field-for-field against live allocator
//!      state — total, free, per-order histogram, largest-free-order,
//!      and the every-op republish count.
//!   3. **Source pins** for the guest-facing wiring that cannot run
//!      on host: the `park_unhandled_user_thread` decode call site in
//!      interrupts.rs, init's `SPAWN_OP_MEM` service op, the `mem`
//!      verb's telemetry reads, and the `fault_probe` initramfs
//!      staging in tools/create-disk.ps1.

#[path = "../../../../shared/src/syscall_abi.rs"]
mod shared_abi;

use shared_abi::TelemetryData;

use crate::mm_s7a::pmm::BuddyAllocator;
use veridian_shared::boot_info::{MemoryMap, MemoryRegion, MemoryRegionKind};

const PAGE: u64 = 4096;

fn kernel_src(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../src/{}", env!("CARGO_MANIFEST_DIR"), rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
        .replace("\r\n", "\n")
}

fn init_src(rel: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../../init/src/{}",
        env!("CARGO_MANIFEST_DIR"),
        rel
    ))
    .unwrap_or_else(|e| panic!("read {rel}: {e}"))
    .replace("\r\n", "\n")
}

fn tool_src(rel: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../../{}",
        env!("CARGO_MANIFEST_DIR"),
        rel
    ))
    .unwrap_or_else(|e| panic!("read {rel}: {e}"))
    .replace("\r\n", "\n")
}

/// Page-aligned host "physical" span (identity-mode PMM — the direct
/// map is never marked ready on host, so intrusive free-list nodes
/// live inside this buffer). Same construction pmm_reservation uses.
fn aligned_span(pages: u64) -> (*mut u8, u64, u64) {
    unsafe {
        let layout =
            std::alloc::Layout::from_size_align((pages * PAGE) as usize, PAGE as usize).unwrap();
        let ptr = std::alloc::alloc(layout);
        assert!(!ptr.is_null());
        let base = ptr as u64;
        (ptr, base, base + pages * PAGE)
    }
}

fn region(start: u64, size: u64, kind: MemoryRegionKind) -> MemoryRegion {
    MemoryRegion { start, size, kind }
}

// ── 1. The telemetry-page ABI contract ─────────────────────────────

/// The `mem` reader dereferences `TelemetryData` at a fixed VA against
/// fields the kernel `core::ptr::write`s once at init — there is no
/// versioning, so a layout change that is not append-only silently
/// renames every counter the shell prints. Pin the PMM tail's order
/// and the one-page bound.
#[test]
fn telemetry_pmm_tail_is_append_only_and_bounded() {
    // The PMM block trails `uptime_ticks` and every field that came
    // before it — Lane-09's fields are the LAST declared, in this
    // exact order (the reader walks them by name, but a reorder would
    // break nothing; the append-only rule is what protects OLD
    // readers, so the offsets must be strictly increasing and dense).
    let up = core::mem::offset_of!(TelemetryData, uptime_ticks);
    let total = core::mem::offset_of!(TelemetryData, pmm_total_frames);
    let free = core::mem::offset_of!(TelemetryData, pmm_free_frames);
    let orders = core::mem::offset_of!(TelemetryData, pmm_free_frames_by_order);
    let largest = core::mem::offset_of!(TelemetryData, pmm_largest_free_order);
    assert!(up < total, "PMM block must be appended after uptime_ticks");
    assert_eq!(total + 8, free, "pmm_total_frames -> pmm_free_frames adjacent u64s");
    assert_eq!(free + 8, orders, "pmm_free_frames -> per-order array adjacent");
    assert_eq!(
        orders + 11 * 8,
        largest,
        "11-order array -> pmm_largest_free_order adjacent"
    );
    // Lane-09 r10 appended `sched_rows` directly after the PMM block —
    // the PMM fields keep their offsets (append-only holds); the
    // scheduler-row block is now the tail. Its own bounds are pinned in
    // lane09_sched_telemetry.
    assert_eq!(
        largest + 8,
        core::mem::offset_of!(TelemetryData, sched_rows),
        "sched_rows must be appended directly after pmm_largest_free_order"
    );
    // The telemetry frame is ONE 4 KiB page (init_telemetry_page
    // allocates a single order-0 frame); the whole struct must fit
    // with room to spare — this bound is the reader's safety margin,
    // not a tight packing requirement.
    assert!(
        core::mem::size_of::<TelemetryData>() <= PAGE as usize,
        "TelemetryData ({} B) must fit its one 4 KiB page",
        core::mem::size_of::<TelemetryData>()
    );
}

/// The drained-pool sentinel the `mem` renderer prints as
/// "none (drained)": `largest_free_order() == None` is published as
/// u64::MAX by both the kernel record path and the host stub — pin the
/// shared spellings so the two sides cannot drift.
#[test]
fn largest_order_none_sentinel_is_u64_max() {
    let kern = kernel_src("syscall/telemetry.rs");
    assert!(
        kern.contains("largest.map(|o| o as u64).unwrap_or(u64::MAX)"),
        "kernel record_pmm_snapshot must publish None as u64::MAX"
    );
    let init = init_src("main.rs");
    assert!(
        init.contains("pmm_max == u64::MAX"),
        "mem renderer must test the u64::MAX drained sentinel"
    );
}

// ── 2. The publish path, end to end on the real buddy allocator ────

/// Every mutating PMM op republishes: init's `add_region` publishes
/// once per region, `allocate`/`free` publish on success. After each
/// op the captured snapshot must equal live allocator state — total,
/// free, the per-order histogram (sum == free), and largest order.
#[test]
fn publish_telemetry_reflects_buddy_state_after_every_op() {
    let (ptr, base, _end) = aligned_span(512); // 2 MiB = one order-9 span
    let mut map = MemoryMap::empty();
    map.add_region(region(base, 512 * PAGE, MemoryRegionKind::Usable));
    // A reservation exercises the split path: carved-out pages must be
    // absent from the published free counts too.
    let stack_base = base + 64 * PAGE;
    let stack_top = stack_base + 32 * PAGE;
    let reserved = [(stack_base, stack_top)];

    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &reserved);
    pmm.verify_reservations(&reserved).expect("reserved span withheld");

    let snap = crate::syscall::telemetry::last_pmm_snapshot()
        .expect("init_with_reservations -> add_region must publish");
    assert!(snap.publishes >= 1, "region init republished the snapshot");
    assert_eq!(snap.total, pmm.total_frames() as u64);
    assert_eq!(snap.free, pmm.free_frames() as u64);
    let order_sum: u64 = snap.per_order.iter().sum();
    assert_eq!(order_sum, snap.free, "per-order histogram must sum to free");
    // Element [o] counts FRAMES held at order o (blocks << o), so each
    // cell is a multiple of 1<<o — the renderer prints it as-is.
    for (o, n) in snap.per_order.iter().enumerate() {
        assert_eq!(n % (1u64 << o), 0, "order-{o} cell must be block-aligned");
    }
    assert_eq!(
        snap.largest,
        pmm.largest_free_order().map(|o| o as u64).unwrap_or(u64::MAX)
    );

    // allocate republishes inside the same PMM lock hold.
    let pubs_before = snap.publishes;
    let f = pmm.allocate(0).expect("order-0 frame");
    let snap = crate::syscall::telemetry::last_pmm_snapshot().unwrap();
    assert_eq!(snap.publishes, pubs_before + 1, "allocate republished exactly once");
    assert_eq!(snap.free, pmm.free_frames() as u64);
    let order_sum: u64 = snap.per_order.iter().sum();
    assert_eq!(order_sum, snap.free);
    assert_eq!(
        snap.largest,
        pmm.largest_free_order().map(|o| o as u64).unwrap_or(u64::MAX)
    );

    // A mid-order allocation walks the split ladder — the histogram
    // must track blocks, not just totals.
    let pubs_before = snap.publishes;
    let big = pmm.allocate(4).expect("order-4 block");
    let snap = crate::syscall::telemetry::last_pmm_snapshot().unwrap();
    assert_eq!(snap.publishes, pubs_before + 1);
    assert_eq!(snap.free, pmm.free_frames() as u64);
    let order_sum: u64 = snap.per_order.iter().sum();
    assert_eq!(order_sum, snap.free);
    assert!(snap.free <= pmm.total_frames() as u64 - 17);

    // free republishes too — the counters land back where the
    // allocator's own books put them.
    let pubs_before = snap.publishes;
    pmm.free(big, 4).expect("free order-4");
    pmm.free(f, 0).expect("free order-0");
    let snap = crate::syscall::telemetry::last_pmm_snapshot().unwrap();
    assert_eq!(snap.publishes, pubs_before + 2, "each free republished once");
    assert_eq!(snap.free, pmm.free_frames() as u64);
    let order_sum: u64 = snap.per_order.iter().sum();
    assert_eq!(order_sum, snap.free);
    pmm.verify_reservations(&reserved).expect("books still consistent");

    // Drain to empty: the published `largest` must hit the u64::MAX
    // sentinel the `mem` renderer prints as "none (drained)".
    let mut held = Vec::new();
    while let Some(a) = pmm.allocate(0) {
        held.push(a);
    }
    assert_eq!(pmm.free_frames(), 0);
    let snap = crate::syscall::telemetry::last_pmm_snapshot().unwrap();
    assert_eq!(snap.free, 0);
    assert_eq!(snap.per_order.iter().sum::<u64>(), 0);
    assert_eq!(snap.largest, u64::MAX, "drained pool publishes the none sentinel");
    // Return everything, then hand the host buffer back.
    for a in held {
        pmm.free(a, 0).expect("return drained frame");
    }
    unsafe {
        std::alloc::dealloc(
            ptr,
            std::alloc::Layout::from_size_align((512 * PAGE) as usize, PAGE as usize).unwrap(),
        )
    }
}

/// The counter the snapshot reads is maintained at exactly the three
/// list-mutation sites — pin them so a future mutation site that
/// forgets the counter fails the suite rather than skewing `mem`.
#[test]
fn free_block_counter_updated_at_all_list_mutations() {
    let pmm = kernel_src("mm/pmm.rs");
    // The three mutation sites each adjust free_blocks_by_order:
    // push_free (+1), pop_free_from_color (-1), remove_free (-1 x2).
    let push = pmm.find("fn push_free").expect("push_free");
    let pop = pmm.find("fn pop_free_from_color").expect("pop_free_from_color");
    let remove = pmm.find("fn remove_free").expect("remove_free");
    assert!(
        pmm[push..pop].contains("free_blocks_by_order[order] += 1"),
        "push_free must count the inserted block"
    );
    assert!(
        pmm[pop..remove].contains("free_blocks_by_order[order] -= 1"),
        "pop_free_from_color must uncount the popped block"
    );
    assert!(
        pmm[remove..].matches("free_blocks_by_order[order] -= 1").count() >= 2,
        "remove_free must uncount at both remove sites"
    );
    // And the publish itself rides every successful alloc/free — the
    // counters are worthless if no op ships them.
    let publishes = pmm.matches("self.publish_telemetry()").count();
    assert!(
        publishes >= 3,
        "add_region + allocate + free each republish (found {publishes})"
    );
    // `mem` reads frames-per-order, not blocks-per-order — the reader
    // relies on `<< o` living inside free_frames_by_order.
    assert!(
        pmm.contains("self.free_blocks_by_order[o] << o"),
        "free_frames_by_order must convert blocks to frames"
    );
}

/// The kernel record path writes every ABI field and the module is
/// re-exported at the `crate::syscall` root the way the host mirror
// stubs it — drift in either spelling breaks the guest link, not a
/// host assert, so pin the call shape by source.
#[test]
fn kernel_record_path_writes_every_field() {
    let kern = kernel_src("syscall/telemetry.rs");
    for field in [
        "pmm_total_frames.store",
        "pmm_free_frames.store",
        "pmm_free_frames_by_order[i].store",
        "pmm_largest_free_order",
    ] {
        assert!(
            kern.contains(field),
            "record_pmm_snapshot must write {field}"
        );
    }
    let mod_rs = kernel_src("syscall/mod.rs");
    assert!(
        mod_rs.contains("pub use telemetry::*"),
        "crate::syscall must re-export the telemetry root"
    );
}

// ── 3. Guest-facing wiring, pinned by source ───────────────────────

/// The park path's #PF line carries the decoded reason; other vectors
/// keep the old line plus the trap name. Pin the call site so a
/// revert can never silently drop the decode.
#[test]
fn park_line_decodes_pf_reason() {
    let intr = kernel_src("arch/x86_64/interrupts.rs");
    assert!(
        intr.contains("let cause = decode_user_pf_cause(frame, fault_addr)"),
        "park path must run the pf_decode classifier"
    );
    assert!(
        intr.contains("reason={}"),
        "the parked #PF line must carry the decoded reason"
    );
    assert!(
        intr.contains("pf::classify(frame.error_code, fault_addr, frame.rsp, leaf, above)"),
        "classify is fed err + cr2 + live rsp + leaf + page-above"
    );
    // The decode walks the FAULTING cr3 (live at trap time), not the
    // kernel page tables — the leaf read must come off CR3.
    assert!(
        intr.contains("mov {}, cr3"),
        "decode_user_pf_cause must walk the faulting CR3"
    );
    // The classifier itself stays pure for this suite's sibling file.
    let pf = kernel_src("mm/pf_decode.rs");
    assert!(
        pf.contains("pub fn classify("),
        "pf_decode::classify must exist for the host mount"
    );
}

/// init's half of `mem`: the spawn service answers op 19 (SPAWN_OP_MEM) with the
/// slot-19 pool watermark + per-row mapped pages, and the verb pulls
/// PMM numbers straight off the telemetry page before that call.
#[test]
fn mem_verb_and_spawn_op_mem_wired() {
    let init = init_src("main.rs");
    assert!(init.contains("const SPAWN_OP_MEM: u64 = 19"));
    assert!(
        init.contains("SPAWN_OP_MEM => spawn_op_mem()"),
        "spawn dispatch must route op 19"
    );
    // The verb reads the three telemetry counters and ends with the
    // svc dump of op 19.
    for field in [
        "pmm_total_frames",
        "pmm_free_frames",
        "pmm_largest_free_order",
        "pmm_free_frames_by_order[o]",
    ] {
        assert!(
            init.contains(field),
            "mem verb must read telemetry field {field}"
        );
    }
    assert!(
        // a9ec12614 fixed the verb to send SPAWN_OP_MEM (19); 16 is
        // SPAWN_OP_VFS_COPY. Pin updated by Hark lane B5 (was stale).
        init.contains("shell_svc_dump(shell_shmem, 19)"),
        "mem verb must end with the SPAWN_OP_MEM (19) svc dump"
    );
    // The service render carries the pool and per-row footprints.
    let op = init.find("fn spawn_op_mem()").expect("spawn_op_mem");
    let body = &init[op..(op + 3000).min(init.len())];
    for needle in ["frameut::free_bytes()", "frameut::watermark()", "mapped_pages"] {
        assert!(
            body.contains(needle),
            "spawn_op_mem must render {needle}"
        );
    }
}

/// `run fault_probe <mode>` is the live #PF evidence: the crate is a
/// workspace member, the build script stages it, and the initramfs
/// tar lists it. Pin the whole chain — a missing link fails the QEMU
/// step with 'not found', which is a weaker signal than this pin.
#[test]
fn fault_probe_is_staged_into_initramfs() {
    let ws = tool_src("Cargo.toml");
    assert!(
        ws.contains("\"fault_probe\""),
        "fault_probe must be a workspace member"
    );
    let disk = tool_src("tools/create-disk.ps1");
    assert!(
        disk.contains("fault_probe\\Cargo.toml"),
        "create-disk must build the fault_probe crate"
    );
    assert!(
        disk.contains("fault_probe.elf"),
        "fault_probe.elf must be copied and tarred into the initramfs"
    );
    // And the payload's own contract: five modes, each ending in a
    // parked #PF the decoder reports.
    let probe = tool_src("fault_probe/src/main.rs");
    for mode in ["ro", "nx", "fetch", "guard", "unmapped"] {
        assert!(
            probe.contains(&format!("b\"{mode}\"")) || probe.contains(mode),
            "fault_probe must implement mode {mode}"
        );
    }
}
