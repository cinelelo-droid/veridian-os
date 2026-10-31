//! Pins for lane `w13-guest-oom` -- the guest-memory deadlock (the
//! boot frontier): the Alpine linux-virt guest parked at ~248s
//! guest-time on a verbatim `Kernel panic - not syncing: System is
//! deadlocked on memory` (carrier log
//! `kernel/logs/w13-self-ipi/carrier-release.host-smp1-m512.log`,
//! fused-tip commit `06e1b4f11` -- the lane directory is absent on
//! `wave1/integration`, the log rides the fused blob).
//!
//! Root cause (cause class a/c -- legitimate exhaustion through
//! under-provisioning, evidence in `docs/adr/W13_GUEST_OOM.md`):
//! `plan_layout` derived `ram_size` solely from the payload footprint
//! (`pref_address + init_size` + the initrd band = 52 MiB), so the
//! guest's own e820 map advertised ~52 MiB and the buddy allocator
//! saw ~16.3 MiB managed after the kernel's own 36.9 MiB reservation
//! (`Memory: 15640K/52860K available`, `DMA/DMA32` dump lines) -- a
//! designed-starvation panic, not a leak: zero `ept violation` lines
//! in the 210,921-line log (the consumer commits every guest page
//! eagerly at plan time; no demand-paging path exists to leak), and
//! the 2,385 bounded `retype_into_slot: untyped failure` lines all
//! end ~line 5140 (staging probe-walk, sources 25/26, watermarks
//! exhausted -- 186k lines before the panic).
//!
//! The fix, per class:
//!   * `vmm_smoke/src/boot/consumer.rs` -- `GUEST_RAM_FLOOR = 256 MiB`
//!     rides `max(aligned_payload_need, floor)` in `plan_layout`;
//!     `PAYLOAD_GRANT_BASE/COUNT` 208/24 -> 512/72 (the child's own
//!     machinery at 240+ fences any count past 32 at the old base).
//!   * `shared/src/syscall_abi.rs` -- `AGENT_MEM_UNTYPED_SLOTS`
//!     [u64; 24] -> [u64; 72]: +1065..1112, the U5-vintage pool
//!     territory surveyed vacant since the U11 relocation.
//!   * `kernel/src/cap/space.rs` -- the pool carve is probe-and-stop
//!     (census print + `break`), never a boot panic on a small host.
//!   * `init/src/loader.rs` -- `pools: 0..71`, `child_base: 512`.
//!
//! Named bounds: QEMU `--memory 768` for the canonical run (288 MiB
//! carve + ~360 MiB kernel + QEMU overhead headroom); the pinned
//! pair's plan is `ram=0x10000000`, `initrd=[0xFE00000,0x10000000)`,
//! zeros 858 4KiB + 121 2MiB = 979 window caps (<= 16,384), CDT
//! census ~4.5k <= 6,144.
//!
//! Two latent holes the floor then surfaced, each closed at its own
//! cause (evidence in `docs/tracku/W13_GUEST_OOM.md`):
//!   * `vmm_smoke/src/main.rs` -- r30-2's bulk-window self-test sat
//!     at `GPA_BULK_BASE = 0x0400_0000`, a hole under the old 52 MiB
//!     plan but real RAM under the floor; its unmap leg retains
//!     intermediate EPT tables, so `pd[32]` stayed a live PT pointer
//!     and the zero-huge leg's 2MiB leaf there refused
//!     (`BadEptMapping` -> `w4 zero-huge gmem_map failed`). Moved to
//!     `0x4000_0000` (1 GiB), above the plan's RAM.
//!   * `kernel/src/vm.rs` -- `MAX_GMEM_MAPPINGS` was 64, sized for
//!     the ~56 MiB plan ("honest cap" comment verbatim); the floored
//!     plan needs ~121 disjoint 2MiB leaf intervals plus the
//!     small/authored extents, so SYS_GMEM_MAP reported
//!     `VmmError::OutOfMemory("gmem mapping tracker")` at leaf ~60.
//!     Raised to 192 and the door print now carries the
//!     `OutOfMemory(kind)` payload instead of the flattened token.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::bzimage::BzImage;
    use crate::vmm_boot::consumer as con;
    use veridian_shared::syscall_abi::{
        AGENT_MEM_POOL_BYTES, AGENT_MEM_SLOT_BYTES, AGENT_MEM_UNTYPED_SLOTS, ASSISTANT_WEIGHT_BYTES,
    };

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const BZIMAGE: &str = "kernel/payloads/linux/bzImage";
    const INITRD: &str = "kernel/payloads/linux/initramfs.cpio";
    const LANE_ADR: &str = "docs/adr/W13_GUEST_OOM.md";
    const LANE_DOC: &str = "docs/tracku/W13_GUEST_OOM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w13-guest-oom.cmd.txt";
    const CARRIER_LOG: &str = "kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    /// The pinned payload pair (checked-in bytes -- the plan pins
    /// re-derive lengths rather than hard-coding them).
    const FILE_LEN: u64 = 10_342_208;
    const INITRD_LEN: u64 = 817_808; /* Re-aim (w15-initramfs-console): the cpio gains the /dev node roster (init bytes byte-identical) */
    const KERNEL_PAGES: u64 = 2522; // ceil((FILE_LEN - 0x3C00) / 4096)
    const INITRD_PAGES: u64 = 200; // ceil(INITRD_LEN / 4096)
    /// The lane's derived plan (the 256 MiB floor over the 52 MiB
    /// payload need).
    const RAM_SIZE: u64 = 0x1000_0000;
    const INITRD_GPA: u64 = 0xFE0_0000;
    const INITRD_END_GPA: u64 = 0x1000_0000;
    /// Zero-run cap census on the floored plan: 858 4KiB + 121 2MiB.
    const ZERO_4K_LEAVES: u64 = 858;
    const ZERO_HUGE_LEAVES: u64 = 121;
    const ZERO_CAPS: u64 = ZERO_4K_LEAVES + ZERO_HUGE_LEAVES;

    fn bz_prefix() -> Vec<u8> {
        let bytes = std::fs::read(anchor_path(BZIMAGE)).expect("checked-in bzImage");
        assert_eq!(
            bytes.len() as u64,
            FILE_LEN,
            "pinned bzImage length drifted"
        );
        bytes[..4096].to_vec()
    }

    /// The pool's slot list is the pinned 72-slot disjoint shape:
    /// 24..28 + 1040..1058 + 1065..1112 -- every entry distinct,
    /// every entry inside the init-root radix (4096).
    #[test]
    fn pool_layout_is_72_disjoint_slots() {
        assert_eq!(AGENT_MEM_UNTYPED_SLOTS.len(), 72);
        assert_eq!(
            &AGENT_MEM_UNTYPED_SLOTS[..24],
            &[
                24, 25, 26, 27, 28, 1040, 1041, 1042, 1043, 1044, 1045, 1046, 1047, 1048, 1049,
                1050, 1051, 1052, 1053, 1054, 1055, 1056, 1057, 1058,
            ]
        );
        // The w13 extension: exactly the surveyed-vacant U5-vintage
        // territory 1065..1112, all below the tmpfs band at 1130.
        for (i, &slot) in AGENT_MEM_UNTYPED_SLOTS[24..].iter().enumerate() {
            assert_eq!(slot, 1065 + i as u64, "extension slot {i} drifted");
            assert!(slot < 1130, "extension slot {slot} at/over the tmpfs fence");
        }
        let mut seen = [false; 4096];
        for &slot in AGENT_MEM_UNTYPED_SLOTS.iter() {
            assert!(slot < 4096, "pool slot {slot} outside init-root radix");
            assert!(!seen[slot as usize], "pool slot {slot} duplicated");
            seen[slot as usize] = true;
        }
    }

    /// Pool totals: 72 x 4 MiB = 288 MiB; the assistant's declared
    /// 96 MiB grant stays inside the pool it draws from (a subset --
    /// the grant is unchanged).
    #[test]
    fn pool_bytes_is_288mib_and_grant_subset() {
        assert_eq!(AGENT_MEM_SLOT_BYTES, 4 * 1024 * 1024);
        assert_eq!(AGENT_MEM_POOL_BYTES, 288 * 1024 * 1024);
        assert_eq!(
            AGENT_MEM_POOL_BYTES,
            AGENT_MEM_SLOT_BYTES * AGENT_MEM_UNTYPED_SLOTS.len() as u64
        );
        assert!(ASSISTANT_WEIGHT_BYTES <= AGENT_MEM_POOL_BYTES);
        assert_eq!(ASSISTANT_WEIGHT_BYTES, 96 * 1024 * 1024);
        let abi = read_anchor(SYSCALL_ABI);
        for needle in [
            "AGENT_MEM_UNTYPED_SLOTS: [u64; 72] = [",
            "AGENT_MEM_SLOT_BYTES: u64 = 4 * 1024 * 1024",
            "AGENT_MEM_POOL_BYTES: u64 =",
        ] {
            assert!(abi.contains(needle), "syscall_abi lost {needle}");
        }
    }

    /// The kernel carve is probe-and-stop, never a boot panic: the
    /// census print names the partial fill, the loop `break`s on the
    /// first allocate miss, and the hard `ok_or` is gone.
    #[test]
    fn carve_is_graceful_probe_and_stop() {
        let space = read_anchor(SPACE_RS);
        for needle in [
            "agent-mem pool carve stopped",
            "let Some(base) = crate::mm::pmm::PMM.lock().allocate(FRAME_UNTYPED_ORDER)",
            "break;",
            "insert_cap_slot(root_cnode_id, slot as usize, cap)",
        ] {
            assert!(space.contains(needle), "space.rs lost {needle}");
        }
        assert!(
            !space.contains("ok_or(\"failed to allocate agent-memory untyped\")"),
            "hard-fail carve returned -- small hosts panic again"
        );
    }

    /// The derived plan on the pinned pair: the 256 MiB working-set
    /// floor wins over the payload need (52 MiB) -- the fix's own
    /// semantics -- and the initrd band rides top-of-RAM 2MiB-aligned.
    #[test]
    fn plan_layout_answers_the_floor() {
        assert_eq!(con::GUEST_RAM_FLOOR, 256 * 1024 * 1024);
        let free =
            con::PAYLOAD_GRANT_COUNT * 4 * 1024 * 1024 - (KERNEL_PAGES + INITRD_PAGES + 16) * 4096;
        let prefix = bz_prefix();
        let bz = BzImage::parse_prefix(&prefix, FILE_LEN).expect("pinned bzImage parses");
        let plan = con::plan_layout(&bz, KERNEL_PAGES, INITRD_LEN, INITRD_PAGES, free)
            .expect("pinned pair fits the floored band");
        assert_eq!(plan.ram_size, RAM_SIZE);
        assert_eq!(plan.initrd_gpa, INITRD_GPA);
        assert_eq!(plan.initrd_end_gpa, INITRD_END_GPA);
        // Need would have aligned to 52 MiB -- the floor, not the
        // payload, answers the plan.
        assert!(plan.ram_size > 0x340_0000);
        // Refusal stays honest: a band that can't carry the plan
        // refuses instead of clamping.
        assert!(
            con::plan_layout(&bz, KERNEL_PAGES, INITRD_LEN, INITRD_PAGES, 8 * 1024 * 1024)
                .is_none()
        );
        let consumer = read_anchor(CONSUMER_RS);
        for needle in [
            "pub const GUEST_RAM_FLOOR: u64 = 256 * 1024 * 1024",
            "core::cmp::max(need.div_ceil(RAM_ALIGN) * RAM_ALIGN, GUEST_RAM_FLOOR)",
        ] {
            assert!(consumer.contains(needle), "consumer.rs lost {needle}");
        }
    }

    /// The grant band relocated: loader `pools` is the full 72-index
    /// pool and `child_base` is 512 -- the old 208 base is fenced by
    /// the zero-window/work/authored machinery at 240+.
    #[test]
    fn grant_band_relocated_to_512() {
        assert_eq!(con::PAYLOAD_GRANT_BASE, 512);
        assert_eq!(con::PAYLOAD_GRANT_COUNT, 72);
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("child_base: 512"),
            "loader band base drifted"
        );
        // The spec hands all 72 pool indices in declared order.
        let span = loader
            .find("untyped_grants: Some(DomainUntypedGrants")
            .expect("vmm spec grant declaration");
        let span = &loader[span..span + 4096];
        assert!(
            span.contains("71,"),
            "pool index 71 absent -- band not 72 wide"
        );
        let consumer = read_anchor(CONSUMER_RS);
        for needle in [
            "PAYLOAD_GRANT_BASE: u64 = 512",
            "PAYLOAD_GRANT_COUNT: u64 = 72",
            "ZERO_WIN_SLOT_BASE: u64 = 240",
            "CONSUMER_WORK_SLOT: u64 = 244",
            "AUTHORED_SLOT_BASE: u64 = 245",
        ] {
            assert!(consumer.contains(needle), "consumer.rs lost {needle}");
        }
        // The old base can't have grown into the band it would have
        // collided with: 208 + 72 > 240.
        assert!(512 + 72 <= 4096);
        assert!(
            208 + 72 > 240,
            "fence argument removed -- re-derive the relocation"
        );
    }

    /// The budget carries the floor end-to-end: staged members + the
    /// zero census + the authored/object caps fit inside the band's
    /// honest room with margin -- and the cap census stays under the
    /// kernel's CDT arena.
    #[test]
    fn budget_carries_floor_end_to_end() {
        let pool = AGENT_MEM_POOL_BYTES;
        // Init's staging draw (tail-first): the window pages plus the
        // info/header pages.
        let staged = (KERNEL_PAGES + INITRD_PAGES + 16) * 4096;
        let room = pool - staged; // 277.3 MiB
                                  // The guest-RAM backing draw: every committed page consumes
                                  // pool bytes (2MiB leaves + 4KiB slivers) -- 245.27 MiB for
                                  // the floored plan's 62,810 zero pages.
        let zero_bytes = ZERO_HUGE_LEAVES * 2 * 1024 * 1024 + ZERO_4K_LEAVES * 4096;
        // Every committed zero page carries exactly one backing: the
        // draw is byte-identical to the 62,810-page commit.
        assert_eq!(zero_bytes, 62_810 * 4096);
        // Draw vs room: the floored plan's whole commit is inside the
        // honest band budget with >20 MiB of headroom.
        assert!(zero_bytes + staged < pool);
        let headroom = room - zero_bytes;
        assert!(
            headroom > 20 * 1024 * 1024,
            "band headroom thin: {headroom}"
        );
        // The window-slot bound is on CAPS, not pages: 979 window
        // slots of 4,096/window x 4 windows -- plus the staged caps,
        // grant band, authored set, and the fabric's ~484 baseline
        // live caps stay under the CDT arena.
        assert!(ZERO_CAPS <= con::ZERO_WIN_COUNT * 4096);
        let census = ZERO_CAPS + 2722 + 72 + 64 + 484;
        assert!(census < 6144, "cap census {census} over MAX_CDT_NODES");
    }

    /// The zero-run cap census re-derived on the floored plan: 858
    /// 4KiB leaves + 121 2MiB leaves = 979 caps -- the value the new
    /// carrier log's `w4 guest zeros=` line reports verbatim.
    #[test]
    fn zero_census_rederived() {
        let plan = con::GpaPlan {
            ram_size: RAM_SIZE,
            kernel_end_gpa: 0xADA_000,
            initrd_gpa: INITRD_GPA,
            initrd_end_gpa: INITRD_END_GPA,
            kernel_pages: KERNEL_PAGES,
            initrd_pages: INITRD_PAGES,
            initrd_first_slot: KERNEL_PAGES + con::PAYLOAD_WINDOW_DATA_BASE,
        };
        let (runs, n) = con::zero_runs(&plan);
        assert_eq!(n, 5);
        let mut small = 0u64;
        let mut huge = 0u64;
        for r in runs.iter().take(n) {
            let start = r.gpa;
            let end = r.gpa + r.pages * 4096;
            let lo = (start + 0x1F_FFFF) & !0x1F_FFFF;
            let hi = end & !0x1F_FFFF;
            if hi > lo {
                huge += (hi - lo) / 0x20_0000;
                small += r.pages - (hi - lo) / 4096;
            } else {
                small += r.pages;
            }
        }
        assert_eq!(small, ZERO_4K_LEAVES);
        assert_eq!(huge, ZERO_HUGE_LEAVES);
        let total: u64 = runs[..n].iter().map(|r| r.pages).sum();
        assert_eq!(total, 62_810);
    }

    /// The fresh canonical log (carrier-release.host-smp1-m768) --
    /// verbatim needles in order: the floored plan line, the new
    /// zeros census, the guest's own e820 advertising the floor
    /// verbatim, the guest's boot stream past the panic point; the
    /// deadlock line is gone.
    #[test]
    fn carrier_log_records_the_fix_verbatim() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "[vmm_smoke] w4 plan: ram=0x10000000",
            "[vmm_smoke] w4 guest zeros=858 (+121x2MiB)",
            "[vmm_smoke] w4 gmem committed: kernel+initrd+zeros+authored",
            "Linux version 6.6.14-0-virt",
            "BIOS-e820: [mem 0x0000000000100000-0x000000000fffffff] usable",
            "Freeing unused kernel image (initmem) memory: 2636K",
            "[vmm_smoke] w4 guest halt after exits=",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The named blocker this lane closes does not recur.
        assert!(
            !log.contains("System is deadlocked on memory"),
            "the deadlock panic recurred under the floored plan"
        );
        // And the carve never reported a partial fill on the canonical
        // host.
        assert!(
            !log.contains("agent-mem pool carve stopped"),
            "canonical host carved a partial pool"
        );
        let mut pos = 0usize;
        for needle in [
            "[vmm_smoke] w4 plan: ram=0x10000000",
            "[vmm_smoke] w4 guest zeros=858 (+121x2MiB)",
            "Linux version 6.6.14-0-virt",
            "printk: console [ttyS0] enabled",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
    }

    /// The two follow-on holes the floor surfaced, now closed: the
    /// r30-2 self-test's bulk window had to move off guest RAM (its
    /// unmap leg retains intermediate tables -- a stale PD slot then
    /// refused the zero-huge leaf at 0x4000000), and the gmem
    /// interval tracker had to grow past the 64-entry bound the old
    /// ~56 MiB plan sized it for (the floored plan needs ~121
    /// disjoint 2MiB leaf intervals plus the small/authored extents).
    #[test]
    fn follow_on_holes_closed() {
        let main_rs = read_anchor("vmm_smoke/src/main.rs");
        for needle in [
            "GPA_BULK_BASE: u64 = 0x4000_0000",
            "retains its",
            "intermediate tables",
        ] {
            assert!(main_rs.contains(needle), "vmm_smoke main.rs lost {needle}");
        }
        assert!(
            !main_rs.contains("GPA_BULK_BASE: u64 = 0x0400_0000"),
            "bulk window back inside guest RAM -- PD-PS refusal returns"
        );
        let vm_rs = read_anchor("kernel/src/vm.rs");
        for needle in ["MAX_GMEM_MAPPINGS: usize = 192", "map_leaf err="] {
            assert!(vm_rs.contains(needle), "vm.rs lost {needle}");
        }
        // 192 = 121 huge-leaf intervals + ~50 small/authored/residue
        // extents with headroom; the old 64 was the ~56 MiB plan's
        // bound verbatim.
        assert!(121 + 50 < 192);
        assert!(64 < 121);
    }

    /// Sidecar + docs exist with the lane's literals: runner/memory
    /// verbatim, the cause class, the pool/band moves.
    #[test]
    fn sidecar_and_docs_hold_the_record() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w13-guest-oom", "--memory 768", "feat/w13-guest-oom"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let adr = read_anchor(LANE_ADR);
        for needle in [
            "deadlocked on memory",
            "plan_layout",
            "AGENT_MEM_UNTYPED_SLOTS",
            "256",
        ] {
            assert!(adr.contains(needle), "ADR missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["deadlocked on memory", "ram=0x10000000", "zeros=858"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// abi-freeze: the sec.13 amendment record names the touched frozen
    /// surface and the manifest carries the 72-slot array verbatim.
    #[test]
    fn abi_freeze_amendment_landed() {
        let doc = read_anchor(FREEZE_DOC);
        for needle in ["w13-guest-oom", "AGENT_MEM_UNTYPED_SLOTS"] {
            assert!(doc.contains(needle), "freeze doc missing {needle}");
        }
        let manifest = read_anchor(MANIFEST);
        for needle in [
            "AGENT_MEM_UNTYPED_SLOTS: [u64; 72] = [ 24, 25, 26, 27, 28, 1040,",
            "1065, 1066",
            "1111, 1112, ]",
        ] {
            assert!(manifest.contains(needle), "manifest missing {needle}");
        }
    }

    /// Lane bookkeeping -- TRACK-U +1 END row with the lane's title
    /// shape, lib.rs sorted MODS/ROWS admits + END decl, and the
    /// successor-admits hatch open for the next END-row lane.
    #[test]
    fn lane_bookkeeping() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w13-guest-oom |"),
            "TRACK-U END row missing"
        );
        assert!(
            tracker.contains("`feat/w13-guest-oom`"),
            "TRACK-U row branch cell missing"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("pub mod r_w13_guest_oom;"), "END decl missing");
        assert!(lib.contains("\"r_w13_guest_oom\""), "MODS admit missing");
        assert!(lib.contains("\"| w13-guest-oom |\""), "ROWS admit missing");
        let _ = successor_admits("w13-guest-oom");
    }
}
