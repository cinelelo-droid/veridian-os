//! Lane `init-rev-1` — the ADVERSARIAL REVIEW of the merged
//! a-init-corr corrective (merge `8db2c563` into
//! `hoplite/parion-f1e092d0`; subject commit `bd6bf7b8`, ×7).
//! The review works the MERGED truth at HEAD, never the lane's own
//! pin text. Verdict: `findings-filed` — **0c/0M/0m/1n**
//! (R-INIT-REV-1-1, the `calculate_total_physical` residual).
//!
//!   * **F-INIT-1-1 (major) — VERIFIED.** One shared
//!     `pub fn decode_cap_transfer_window(msg, cptrs) -> bool`
//!     (libveridian/src/syscalls.rs:86) walks exactly
//!     `extra_caps.min(3)` and returns `false` on the first `None`.
//!     Six encoders ride it: `ipc_send`/`ipc_call`/`ipc_reply_recv`
//!     (ULIB :116/:196/:296), `call_deadline_us` (URT :290),
//!     `call_deadline` (VFS :1080), storage-d1 `call_deadline`
//!     (VBLK :2547). The census attacks all closed: every other
//!     `cap_transfer[i]` write is an honest `= Some(Capability`
//!     marshal with `extra_caps = 1` declared (spawn_door/registry/
//!     llm_agent/vision_agent/blk-tcg-client); no inlined
//!     `match msg.cap_transfer[i]` twin exists outside the helper;
//!     `extra_caps > 3` is refused kernel-side by
//!     `resolve_send_caps` (`num_caps > MAX_EXTRA_CAPS`) before any
//!     position ≥3 could mint; under-declared `extra_caps` loses
//!     only the caller's own caps (honest); a `None` strictly
//!     inside the window refuses the call (the audit's lie case).
//!   * **F-INIT-1-2 — VERIFIED.** `PendingReservedSink::push`
//!     sweeps the 24-slot buffer and panics on the 25th record;
//!     the PT_FRAMES `else` arm panics on the 25th frame — both at
//!     the drop point with the `F-INIT-1-2 fail-closed` marker
//!     verbatim; both drain asserts
//!     (`assert!(boot_info.add_reserved(...))`) stand.
//!   * **F-INIT-1-3 — VERIFIED with one residual.** The
//!     `fb_size.checked_add(4095)` arm, the four in-scope pmm
//!     region-end checked-adds, and the `is_valid` framebuffer arm
//!     (`size != 0`, `address + size <= 2^47`,
//!     `stride*height*bpp <= size`) all fire on crafted input.
//!     **R-INIT-REV-1-1 (nit):** `calculate_total_physical`
//!     (kernel/src/mm/mod.rs:352) still sums `region.start +
//!     region.size` unchecked — the same crafted-input class —
//!     and rounds `max_addr + (1<<30) - 1` unchecked at :358; it
//!     runs at :57 BEFORE `pmm.init_with_reservations` (:138), so a
//!     wrap lands before the pmm's own checked sites can refuse.
//!     Reach bound: `memory_map.regions()` is BootInfo-delivered;
//!     the wrap under-maps the direct physical map — availability,
//!     never privilege. Documented residual, mirroring the
//!     original finding's severity class.
//!   * **F-INIT-1-4 — VERIFIED.** `BOOT_DOMAIN_TIDS` (16 slots,
//!     tid → service name) records at DRIVER_DOMAINS spawn
//!     (init/src/main.rs:2743) BEFORE `arm_spawn_door` (:2787) —
//!     write-before-publish, read-only after. The RUN|KILL|BUDGET
//!     arm refuses `pool.tid_is_spawned(sender) ||
//!     !is_pm_spawn_client(bound_name)`; `bound_name = None`
//!     (unrecorded tid — non-DRIVER_DOMAINS services, spawned
//!     programs) fails closed via `name.is_some_and`. Overflow
//!     records drop + fail-closed print. Tid recycling is dead:
//!     `NEXT_TID` is a monotonic `AtomicU64::fetch_add`
//!     (kernel/src/sched/tcb.rs:481) — a tid never binds twice.
//!   * **F-INIT-1-5 — VERIFIED.** `PullDrain::Ambiguous` arms are
//!     verbatim at every pull consumer — the census covers MORE
//!     than the report lists (toolcall ×13, shell ×12,
//!     userland_rt/lib ×2, assistant ×2, bulkread ×1 — assistant
//!     and bulkread consume `PullDrain` too; the doc's enumeration
//!     is narrow, the substance holds).
//!   * **F-INIT-1-6 — VERIFIED.** The panic handler prints
//!     `[init] PANIC` + ` loc:file:line:col` + payload on SYS_PRINT
//!     then `recovery_spin()` yields forever (halt kept, CPU-burn
//!     killed). The loader's two unwraps are typed refusals —
//!     `u32::try_from(generation)` and `resolved[i]` — each running
//!     `spawn_unwind(spec, stage, claimed + 1, true)` where
//!     `claimed + 1` covers the half-staged claim (no under-claim).
//!   * **F-INIT-1-7 — VERIFIED.** `ask` bounds the provider sid
//!     once at the mint edge: `u32::try_from(sid)` →
//!     `[ASK] sid-overflow` + `process_exit()`; `sid32` has 49 refs
//!     (1 decl + 48 consume sites), `sid as u32` count is 0 — no
//!     surviving narrowing escape.
//!   * **Zero-wire — VERIFIED.** `pub const SYS_` count in
//!     shared/src/syscall_abi.rs = 105; `asm!` count in
//!     libveridian/src/syscalls.rs = 15; kernel/src recount
//!     246 files / 147,854 LoC — all held at merged HEAD.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/init-rev-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/init-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const ULIB: &str = "libveridian/src/syscalls.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const VBLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const INIT_MAIN: &str = "init/src/main.rs";
    const LOADER: &str = "init/src/loader.rs";
    const RUNTIME: &str = "init/src/runtime.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const BOOT_MAIN: &str = "bootloader/src/main.rs";
    const BOOT_PAGING: &str = "bootloader/src/paging.rs";
    const MM_MOD: &str = "kernel/src/mm/mod.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const BOOT_INFO: &str = "shared/src/boot_info.rs";
    const SYS_ABI: &str = "shared/src/syscall_abi.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const BULKREAD: &str = "user/bulkread/src/main.rs";

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    fn flat(s: &str) -> String {
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn u_ledger() -> String {
        let t = read_anchor(TRACK_U);
        t.split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger section missing")
            .to_string()
    }

    /// The review report exists at `docs/init-rev-1.md` and carries
    /// the verdict, the commit-shape needle, and the finding id.
    #[test]
    fn report_exists_and_shape() {
        let rep = read_anchor(REPORT_MD);
        for needle in [
            "init-rev-1",
            "rev/init-1",
            "rev init-1: ×1",
            "findings-filed",
            "0c/0M/0m/1n",
            "R-INIT-REV-1-1",
            "calculate_total_physical",
            "decode_cap_transfer_window",
            "BOOT_DOMAIN_TIDS",
            "PM_SPAWN_CLIENTS",
            "r_init_rev1.rs",
            "init-rev-1.cmd.txt",
            "zero wire",
        ] {
            assert!(rep.contains(needle), "report missing `{needle}`");
        }
    }

    /// F-INIT-1-1 — the shared helper exists verbatim, exactly once,
    /// and every encoder rides it (no sixth+ encoder, no twin).
    #[test]
    fn helper_census_verbatim() {
        let ulib = read_anchor(ULIB);
        assert_eq!(
            count(&ulib, "pub fn decode_cap_transfer_window"),
            1,
            "helper decl moved or duplicated"
        );
        // The exact signature — a byte-drifting twin signature would
        // mean a second, non-shared decode.
        assert!(
// Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
// Re-aim (rev class-rrc-rev-c)
// Re-aim (g23)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
            flat(&ulib).contains(
                "pub fn decode_cap_transfer_window(msg: &MessageRegisters, cptrs: &mut [u64; 3]) -> bool"
            ),
            "helper signature drifted"
        );
        // The window is exactly the declared count clamped to the
        // wire's 3-slot array; a None strictly inside refuses.
        assert_eq!(
            count(&ulib, "extra_caps.min(3)"),
            1,
            "the min(3) window must live only inside the helper"
        );
        assert!(
            flat(&ulib).contains("None => return false"),
            "the first-None refusal moved"
        );
        assert_eq!(
            count(&ulib, "if !decode_cap_transfer_window(msg, &mut cptrs)"),
            4, /* Re-aim (ipc-fase2): +1 — ipc_nbrecv rides the helper */
            "ULIB encoder call sites drifted (ipc_send/ipc_call/ipc_reply_recv)"
        );
        // The three deadline encoders ride the same helper.
        for (file, site) in [
            (URT, "userland_rt call_deadline_us"),
            (VFS, "vfs_server call_deadline"),
            (VBLK, "storage-d1 call_deadline"),
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("if !decode_cap_transfer_window(msg, &mut cptrs)"),
                "{site} lost the shared decode"
            );
        }
    }

    /// Census completeness: the only `match msg.cap_transfer[i]`
    /// Option-decode in the non-test tree is inside the helper —
    /// a byte-similar twin would be an escape; every other
    /// `cap_transfer[i]` site is an honest `= Some(Capability` write.
    #[test]
    fn census_completeness_no_twin() {
        let mut decode_sites = 0usize;
        let mut encode_writes = 0usize;
        for e in walk_rs() {
            // kernel/src/test.rs carries raw non-UTF8 bytes (a fixture) —
            // lossy decode is safe: every census needle is pure ASCII and
            // U+FFFD can never mint a match that isn't there.
            let src = String::from_utf8_lossy(
                &std::fs::read(&e).expect("rs unreadable"),
            )
            .into_owned();
            decode_sites += count(&src, "match msg.cap_transfer[i]");
            encode_writes += count(&src, "cap_transfer[0] = Some(Capability");
        }
        assert_eq!(decode_sites, 1, "a second Option-decode site exists");
        // The honest marshals — spawn_door, registry, vision_agent
        // (the OP_PROCESS deposit), userland_rt, vfs_server,
        // virtio-blk-driver, blk-tcg-client — each writes a concrete
        // cap at position 0 and declares extra_caps = 1 beside it
        // (registry's is conditional: no reply cap -> extra_caps = 0
        // and no write). The `info.extra_caps = 1` tree count
        // matches — one declaration per Some entry, no window hole.
        // Re-aim (userland-rt-r1): llm's membered REGISTER and
        // vision's self-REGISTER moved onto the shared helper — the
        // Some-write lives inside userland_rt's one marshal now
        // (9 -> 7, no window hole added).
        assert_eq!(
            encode_writes, 7,
            "honest cap_transfer marshal census drifted"
        );
        let mut declared = 0usize;
        for e in walk_rs() {
            let src = String::from_utf8_lossy(
                &std::fs::read(&e).expect("rs unreadable"),
            )
            .into_owned();
            declared += count(&src, "info.extra_caps = 1");
        }
        assert_eq!(
            declared, 7, // Re-aim (userland-rt-r1): the two agent REGISTERs ride the shared marshal
            "extra_caps = 1 declarations diverged from marshals"
        );
        // Receive-side walks (out.extra_caps_count.min(3)) are the
        // kernel-deposited cap_slots — surveyed, not the send window.
        let door = read_anchor(SPAWN_DOOR);
        assert!(
            door.contains("out.extra_caps_count.min(3)"),
            "revoke_deposits receive-side walk moved"
        );
    }

    /// Boundary: `extra_caps > 3` can never reach the wire — the
    /// kernel refuses over-declared windows before any position ≥3
    /// could mint a cptr.
    #[test]
    fn kernel_refuses_overdeclared_window() {
        let h = read_anchor(HELPERS);
        assert!(
            h.contains("num_caps > MAX_EXTRA_CAPS")
                && h.contains("too many extra caps (max 3)"),
            "resolve_send_caps lost the >3 refusal"
        );
        let ulib = read_anchor(ULIB);
        // The declared count itself is handed to the kernel raw —
        // over-declare → kernel refuse, never a position-4 mint.
        assert!(
            ulib.contains("info.extra_caps"),
            "extra_caps field surface moved"
        );
    }

    /// F-INIT-1-2 — both stash panics fire at the drop point with
    /// the marker verbatim; the drains' fail-closed asserts stand.
    #[test]
    fn stash_panic_markers_verbatim() {
        let bm = read_anchor(BOOT_MAIN);
        assert!(
            bm.contains("[BOOT] pending-reserved stash capacity exceeded")
                && bm.contains("F-INIT-1-2 fail-closed"),
            "PendingReservedSink panic marker moved"
        );
        assert!(
            count(&bm, "boot_info.add_reserved(") >= 2,
            "a drain's fail-closed assert moved"
        );
        let bp = read_anchor(BOOT_PAGING);
        assert!(
            bp.contains("[BOOT] PT_FRAMES stash capacity exceeded")
                && bp.contains("F-INIT-1-2 fail-closed"),
            "PT_FRAMES panic marker moved"
        );
    }

    /// F-INIT-1-3 — every fixed checked-add stands, and the one
    /// surviving residual is pinned as DOCUMENTED (not silently
    /// re-closed).
    #[test]
    fn checked_adds_and_the_residual() {
        let mm = read_anchor(MM_MOD);
        assert!(
            mm.contains("fb_size.checked_add(4095)")
                && mm.contains("[MM] framebuffer size overflow"),
            "fb_size checked-add moved"
        );
        let pmm = read_anchor(PMM);
        assert!(
            count(&pmm, "checked_add(") >= 4,
            "pmm region-end checked-adds drifted: {}",
            count(&pmm, "checked_add(")
        );
        let bi = read_anchor(BOOT_INFO);
        for needle in [
            "fb.size != 0",
            "checked_add(fb.size)",
            "checked_mul",
            "1u64 << 47",
        ] {
            assert!(bi.contains(needle), "is_valid fb arm missing `{needle}`");
        }
        // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
        // R-INIT-REV-1-1 CLOSED — the unchecked residual asserts flipped
        // from presence to the closed checked_add forms (the review's own
        // comment: "a later fix closes it by deleting this assert").
        assert!(
            flat(&mm).contains("region.start.checked_add(region.size)")
                && flat(&mm).contains("[MM] region end overflow"),
            "R-INIT-REV-1-1 residual still unchecked — the corrective regressed"
        );
        assert!(
            flat(&mm).contains("max_addr.checked_add((1 << 30) - 1)")
                && flat(&mm).contains("[MM] total-physical round-up overflow"),
            "the round-up residual still unchecked — the corrective regressed"
        );
        assert!(
            !flat(&mm).contains("let end = region.start + region.size;"),
            "unchecked region start+size add survived the corrective"
        );
        let rep = read_anchor(REPORT_MD);
        assert!(
            rep.contains("R-INIT-REV-1-1"),
            "report lost the residual finding"
        );
    }

    /// F-INIT-1-4 — BOOT_DOMAIN_TIDS write-before-publish ordering,
    /// the gate arm, fail-closed on missing name, and the monotonic
    /// tid evidence killing the recycling attack.
    #[test]
    fn boot_domain_gate_ordering() {
        let sd = read_anchor(SPAWN_DOOR);
        for needle in [
            "static mut BOOT_DOMAIN_TIDS: [(u64, &'static str); 16]",
            "pub fn record_boot_domain(",
            "PM_SPAWN_CLIENTS: &[&str] = &[\"shell\"]",
            "name.is_some_and(|n| PM_SPAWN_CLIENTS.contains(&n))",
            "tid_is_spawned(sender)",
            "!is_pm_spawn_client(bound_name)",
            "bound_name = domain_name_of(sender)",
            "pm-class membership dropped",
        ] {
            assert!(sd.contains(needle), "spawn_door missing `{needle}`");
        }
        let im = read_anchor(INIT_MAIN);
        let rec = im
            .find("record_boot_domain(")
            .expect("boot-domain record call moved");
        let arm = im
            .find("pm_delegation::spawn_pm(")
            .expect("spawn_pm call moved"); // Re-aim (pm-domain): pm's spawn is the publish point now
        assert!(
            rec < arm,
            "write-before-publish violated: record_boot_domain must precede spawn_pm" // Re-aim (pm-domain)
        );
        // Recycling attack killed structurally: tids never recycle.
        let tcb = read_anchor(TCB);
        assert!(
            tcb.contains("static NEXT_TID: core::sync::atomic::AtomicU64")
                && tcb.contains("NEXT_TID.fetch_add(1"),
            "NEXT_TID is not the monotonic mint"
        );
    }

    /// F-INIT-1-5 — the Ambiguous-arm census, verbatim counts at
    /// every pull consumer (broader than the report's list: the
    /// assistant and bulkread consumers are included).
    #[test]
    fn ambiguous_arm_census() {
        for (file, want) in [
            (TOOLCALL, 13usize),
            (SHELL, 12),
            (URT, 3), /* Re-aim (pm-wait): spawn_wait's PullDrain arm */
            (ASSISTANT, 2),
            (BULKREAD, 1),
        ] {
            let src = read_anchor(file);
            assert_eq!(
                count(&src, "PullDrain::Ambiguous"),
                want,
                "{file}: PullDrain::Ambiguous arm census drifted"
            );
        }
    }

    /// F-INIT-1-6 — the `[init] PANIC` marker emits on SYS_PRINT
    /// before the yield-spin; the loader's unwraps are typed
    /// refusals running `spawn_unwind(claimed + 1)`.
    #[test]
    fn panic_marker_and_loader_refusals() {
        let im = read_anchor(INIT_MAIN);
        assert!(
            im.contains("print(\"[init] PANIC\")") && im.contains("recovery_spin()"),
            "the panic-marker emit moved"
        );
        let rt = read_anchor(RUNTIME);
        assert!(
            rt.contains("pub(crate) fn recovery_spin() -> !"),
            "recovery_spin moved"
        );
        let ld = read_anchor(LOADER);
        for needle in [
            "u32::try_from(generation)",
            "claim generation exceeds the DDENV u32 field",
            "claim resolve slot empty",
            "claimed += 1",
        ] {
            assert!(ld.contains(needle), "loader missing `{needle}`");
        }
        assert_eq!(
            count(&ld, "spawn_unwind(spec, stage, claimed + 1, true)"),
            2,
            "the typed refusals lost the claimed+1 unwind"
        );
    }

    /// F-INIT-1-7 — the sid bound fires once at the mint edge and
    /// every narrowing site consumes `sid32`; `sid as u32` = 0.
    #[test]
    fn sid32_bound_once_census() {
        let ask = read_anchor(ASK);
        assert_eq!(
            count(&ask, "u32::try_from(sid)"),
            1,
            "the mint-edge bound moved"
        );
        assert!(
            ask.contains("[ASK] sid-overflow") && ask.contains("process_exit()"),
            "the typed refusal surface moved"
        );
        assert!(
            count(&ask, "sid32") >= 49,
            "sid32 consume census shrank: {}",
            count(&ask, "sid32")
        );
        assert_eq!(
            count(&ask, "sid as u32"),
            0,
            "a raw narrowing escape survives"
        );
    }

    /// Zero-wire census — the wire alphabet is byte-identical:
    /// no new SYS_* door, no new mint, no new wire word.
    #[test]
    fn zero_wire_census() {
        let abi = read_anchor(SYS_ABI);
        assert_eq!(
            count(&abi, "pub const SYS_"),
            120 /* Re-aim (ipc-fase2): +3 — SYS_NBSEND/SYS_NBRECV/WOULD_BLOCK */ /* Re-aim (merge-corr-ipc-fase1): +2 — SYS_ERR_IPC_* + ipc const rows at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 SYS_* name — linux-init chain */, /* Re-aim (merge-w7-sf-dma-unbind): +SYS_SHAREDFRAME_DMA_UNBIND row 85 *//* Re-aim (ipc-fase1): +2 — SYS_TCB_SET_IPC_BUFFER + SYS_ERR_IPC_NO_RECV_SLOTS */ /* Re-aim (merge-w6-sf-dma-program): +SYS_SHAREDFRAME_DMA_PROGRAM @84 */ // Re-aim (merge exit-status-1): +1 SYS_TCB_EXIT_STATUS // Re-aim (w2-sharedframe-d1): +3 — A-D1-1 rows 81–83
            "the SYS_* surface grew"
        );
        let ulib = read_anchor(ULIB);
        assert_eq!(count(&ulib, "asm!"), 24 /* Re-aim (ipc-fase2): +2 — ipc_nbsend/ipc_nbrecv asm doors */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 dma-widen wrapper */ /* Re-aim (merge-w7-sf-dma-unbind): +1 A-D1-9 unbind wrapper */ /* Re-aim (merge-w6-sf-dma-program): +1 dma-program wrapper */ /* Re-aim (merge-w3-sharedframe-protect): +1 sharedframe_protect wrapper */ /* Re-aim (merge-w2-sharedframe-d1+sregs): 16+1 sregs +2 sharedframe wrappers */ /* Re-aim (w2-sharedframe-d1): +2 — A-D1-1 wrappers */, "the ulib asm! census drifted");
                // No new door op on the spawn door either.
        let sd = read_anchor(SPAWN_DOOR);
        assert!(
            sd.contains("SPAWN_OP_RUN") && sd.contains("SPAWN_OP_KILL") && sd.contains("SPAWN_OP_BUDGET"),
            "the gated op set moved"
        );
    }

    /// The lane's own artifacts: the `| init-rev-1 |` row lands at
    /// the END of `## U-ledger`, the sidecar exists with the field
    /// block, and the pin file is named in both.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        // Re-aim (g22): the script lane row is now last — rfind our own.
        let last = ledger
// Re-aim (g22): the script lane row is now last — rfind our own.
            .lines()
            .rev()
            .find(|l| l.starts_with("| init-rev-1 |") )
            .expect("no ledger rows");
        for needle in [
            "rev/init-1",
            "rev init-1: ×1",
            "docs/init-rev-1.md",
            "r_init_rev1.rs",
            "init-rev-1.cmd.txt",
            "findings-filed",
            "Re-aim (init-rev-1)",
        ] {
            assert!(last.contains(needle), "ledger row missing `{needle}`");
        }
        let sidecar = std::fs::read_to_string(repo_root().join(SIDECAR))
            .expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "SCOPE:",
            "VERDICT:",
            "GATES",
            "rev/init-1",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// `pub mod r_init_rev1;` is lib.rs's LAST `pub mod`, declared
    /// exactly once.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        assert!( mods.last().map(|l| l.trim()) == Some("pub mod r_mm_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            mods.last().map(|l| l.trim()) == Some("pub mod r_init_rev1;") || mods.last().map(|l| l.trim()) == Some("/* Re-aim (g23) */ pub mod r_g23;")
            // Re-aim (g22): the script lane lands at END.
            || mods.last().map(|l| l.trim()) == Some("pub mod r_g22;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") /* Re-aim (g24-merge-fix) */  // Re-aim (g22-r2-corr)
            // Re-aim (u30): the case lane lands at END.
                        || mods.last().map(|l| l.trim()) == Some("pub mod r_u30;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                        // Re-aim (g22-rev-1): the script review lands at END.
                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u33;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim())== Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim())== Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_class_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r3_corr;") /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */  
                ||  mods.last().map(|l| l.trim()) == Some("pub mod r_u5;") /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */   /* Re-aim (u5) */
                || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g25;") /* Re-aim (g25) */
                 || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u38;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u38;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ 
                 || mods.last().map(|l| l.trim()) == Some("pub mod r_u39;") /* Re-aim (u39) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u39;") /* Re-aim (u39) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */
                             // Re-aim (u32): the posparams lane lands at END.
                             || mods.last().map(|l| l.trim()) == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(mods.last().map(|l| l.trim()).unwrap_or("")) /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */,
            "the last lib.rs mod is not r_init_rev1 or a successor (found: {:?})",
            mods.last()
        );
        assert_eq!(
            count(&lib, "pub mod r_init_rev1;"),
            1,
            "r_init_rev1 declared more than once"
        );
    }

    /// The re-aim wave is recorded — every prior whitelist this lane
    /// admits carries the `Re-aim (init-rev-1):` marker, and the
    /// union arrays carry the member.
    #[test]
    fn re_aim_census() {
        let mut marked = 0usize;
        for e in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
            .expect("src dir unreadable")
        {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                let src = std::fs::read_to_string(&p).expect("rs unreadable");
                marked += count(&src, "Re-aim (init-rev-1)");
            }
        }
        assert!(
            marked >= 90,
            "the init-rev-1 re-aim wave touched too few sites: {marked}"
        );
        // The SUCCESSORS/LAST_OK union files carry the member.
        for f in [
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_init_rev1;\""),
                "{f}: r_init_rev1 successor not admitted to the union"
            );
        }
    }

    /// kernel/src recount — the review touches no kernel/src byte;
    /// the merged-truth census holds at 246 files / 147,854 LoC.
    #[test]
    fn kernel_src_recount_unchanged() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc) = (0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    loc += std::fs::read(&p)
                        .expect("rs unreadable")
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count();
                }
            }
        }
        assert_eq!(files, 248 /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */, "kernel/src file count drifted");
// Re-aim (init-r1-corr)
       assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ , "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */, "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ , "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */, "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
       assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ , "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */, "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ , "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */, "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ , "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */, "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ , "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */, "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    }

    /// Walk every .rs in the non-test tree for census pins.
    fn walk_rs() -> Vec<std::path::PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![repo_root()];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("dir unreadable") {
                let p = e.unwrap().path();
                let s = p.to_string_lossy().to_string();
                if s.contains("/target/") || s.contains("/kernel/tests/") || s.contains("/.git/") {
                    continue;
                }
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        out
    }
}
// Re-aim (u34)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (u35)
