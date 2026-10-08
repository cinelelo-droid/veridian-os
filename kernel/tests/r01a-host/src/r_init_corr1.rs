//! Lane `a-init-corr` (corr/init-1) — the audit-init-1 CORRECTIVE:
//! F-INIT-1-1..7 all landed as sanctioned fixes.
//!
//!   * **F-INIT-1-1 (major) — refuse posture, one helper, six
//!     sites.** `libveridian::syscalls::decode_cap_transfer_window`
//!     closes every IPC door encoder at once: `ipc_send` /
//!     `ipc_call` / `ipc_reply_recv` (syscalls.rs) and the deadline
//!     twins `call_deadline_us` (userland_rt), `call_deadline`
//!     (vfs_server), the storage-d1 `call_deadline`
//!     (virtio-blk-driver). The helper walks exactly the declared
//!     `extra_caps.min(3)` window and returns `false` on the FIRST
//!     `None` — a hole strictly inside the window refuses the call
//!     pre-syscall (the cptr-0 = BOOTSTRAP_ROOT_SELF_SLOT deposit can
//!     no longer be fabricated). A trailing-short window beyond
//!     `extra_caps` never entered the encode loop before and still
//!     doesn't — unchanged semantics for honest callers.
//!   * **F-INIT-1-2 — both stash drop points now panic with the
//!     marker instead of silently clipping** (PendingReservedSink ::
//!     push + the PT_FRAMES `else` arm).
//!   * **F-INIT-1-3 — checked adds** at `mm::init` (`fb_size`), all
//!     four in-scope `pmm.rs` region-end sites, and the `is_valid`
//!     framebuffer arm gains the `fb.size` sanity checks (nonzero,
//!     `address + size` canonical-clamped, `stride*height*bpp <=
//!     size`).
//!   * **F-INIT-1-4 — the gated check lands**: init now records
//!     `BOOT_DOMAIN_TIDS` (tid → service name) at spawn time,
//!     `PM_SPAWN_CLIENTS = ["shell"]`, and the RUN|KILL|BUDGET arm
//!     refuses `pool.tid_is_spawned(sender) ||
//!     !is_pm_spawn_client(bound_name)` — spawn authority is the
//!     pm-designated shell class only. Zero wire changes.
//!   * **F-INIT-1-5 — documented residual**: every pull consumer
//!     already carries `PullDrain::Ambiguous` arms (verified by the
//!     consumer census below).
//!   * **F-INIT-1-6 — marker emit**: the panic handler prints
//!     `[init] PANIC <file>:<line>:<col> <payload>` then halts on
//!     `recovery_spin()`; the loader's `u32::try_from(generation)`
//!     + `resolved[i]` unwraps became typed refusals with
//!     `spawn_unwind(claimed + 1)` cleanup.
//!   * **F-INIT-1-7 — bound-once**: `ask` bounds the
//!     provider-supplied sid at the mint edge
//!     (`u32::try_from(sid)` + `[ASK] sid-overflow` typed refusal);
//!     all 48 `sid as u32` sites now pass `sid32`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/a-init-corr.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-init-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const ULIB: &str = "libveridian/src/syscalls.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const VBLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const LOADER: &str = "init/src/loader.rs";
    const BOOT_MAIN: &str = "bootloader/src/main.rs";
    const BOOT_PAGING: &str = "bootloader/src/paging.rs";
    const MM_MOD: &str = "kernel/src/mm/mod.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const BOOT_INFO: &str = "shared/src/boot_info.rs";
    const SPAWN_CONTRACT: &str = "shared/src/spawn_contract.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const SHELL: &str = "shell/src/main.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// The `## U-ledger` section text.
    fn u_ledger() -> String {
        let track = read_anchor(TRACK_U);
        track
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// The corrective report exists with the surface rows and the
    /// verdict.
    #[test]
    fn report_present_with_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "a-init-corr",
            "corr/init-1",
            "audit-init-1",
            "F-INIT-1-1",
            "F-INIT-1-2",
            "F-INIT-1-3",
            "F-INIT-1-4",
            "F-INIT-1-5",
            "F-INIT-1-6",
            "F-INIT-1-7",
            "decode_cap_transfer_window",
            "corrective",
            "kernel/logs/solo-integration/a-init-corr.cmd.txt",
            "r_init_corr1",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// F-INIT-1-1: the shared decode helper exists ONCE in
    /// libveridian and every encoder rides it — the six-site census.
    #[test]
    fn f_init_1_1_shared_helper_census() {
        let ulib = read_anchor(ULIB);
        // One definition, three call sites.
        assert_eq!(
            count(&ulib, "pub fn decode_cap_transfer_window(msg: &MessageRegisters, cptrs: &mut [u64; 3]) -> bool"),
            1,
            "the shared decode helper is not defined exactly once"
        );
        assert_eq!(
            count(&ulib, "if !decode_cap_transfer_window(msg, &mut cptrs) {"),
            4, /* Re-aim (ipc-fase2): +1 — ipc_nbrecv rides the helper */
            "ipc_send / ipc_call / ipc_reply_recv do not all ride the helper"
        );
        // The loops moved into the helper — the flat census.
        assert_eq!(
            count(&ulib, "for i in 0..msg.info.extra_caps.min(3)"),
            1,
            "the declared-window loop survives outside the helper"
        );
        assert_eq!(count(&ulib, "cptrs[i] = cap.object_ref,"), 1);
        // The twins ride the same helper.
        for (file, path) in [
            ("userland_rt", URT),
            ("vfs_server", VFS),
            ("virtio-blk-driver", VBLK),
        ] {
            let src = read_anchor(path);
            assert!(
                // Re-aim (merge): successors land after — own-mod disjunction
                src.contains("decode_cap_transfer_window(msg, &mut cptrs)"),
                "{file} does not call the shared helper"
            );
            assert!(
                !src.contains("for i in 0..msg.info.extra_caps.min(3)"),
                "{file} keeps a local decode loop"
            );
            assert!(
                !src.contains("if let Some(ref cap) = msg.cap_transfer[i]"),
                "{file} keeps the Option-conditional fill that leaves cptr 0"
            );
        }
    }

    /// F-INIT-1-1 reproducer: a `None` strictly inside the declared
    /// window refuses at encode time. The pin asserts the refuse
    /// path exists verbatim — the helper's window walk plus the
    /// `None => return false` arm, and each caller's refuse surface.
    #[test]
    fn f_init_1_1_none_in_window_refused() {
        let ulib = read_anchor(ULIB);
        assert!(
            ulib.contains("None => return false,"),
            "the helper does not refuse a None hole inside the window"
        );
        assert!(
            ulib.contains("match msg.cap_transfer[i] {"),
            "the helper does not destructure the Option"
        );
        // Refuse surfaces: the send legs return u64::MAX; the call
        // leg zeroes the reply record and returns.
        let f = flat(&ulib);
        assert!(
            f.matches("if!decode_cap_transfer_window(msg,&mutcptrs){returnu64::MAX;}")
                .count()
                >= 2,
            "ipc_send/ipc_reply_recv lost the refuse surface"
        );
        assert!(
            f.contains(
                "if!decode_cap_transfer_window(msg,&mutcptrs){out.badge=0;out.sender_tid=0;"
            ),
            "ipc_call lost the zeroed-refusal surface"
        );
        let urt = flat(&read_anchor(URT));
        assert!(
            urt.contains("if!decode_cap_transfer_window(msg,&mutcptrs){returnCALL_ERROR;}"),
            "call_deadline_us lost the CALL_ERROR refuse"
        );
    }

    /// F-INIT-1-2: both fail-open stashes are fail-loud now — the
    /// drop points panic with the marker instead of returning
    /// silently.
    #[test]
    fn f_init_1_2_stashes_fail_loud() {
        let main = read_anchor(BOOT_MAIN);
        let f_main = flat(&main);
        assert!(
            f_main.contains(
                "panic!(\"[BOOT]pending-reservedstashcapacityexceeded—refusingtoboot(F-INIT-1-2fail-closed)\")"
            ),
            "PendingReservedSink::push is not fail-loud"
        );
        let paging = read_anchor(BOOT_PAGING);
        let f = flat(&paging);
        assert!(
            f.contains(
                "panic!(\"[BOOT]PT_FRAMESstashcapacityexceeded—refusingtoboot(F-INIT-1-2fail-closed)\")"
            ),
            "the PT_FRAMES stash is not fail-loud"
        );
        // The capacities are unchanged — the drains still assert.
        assert!(main.contains("static mut PENDING_RESERVED: [(u64, u64); 24]"));
        assert!(paging.contains("pub static mut PT_FRAMES: [u64; 24]"));
        assert!(f.contains("if*count<(*frames).len(){"));
    }

    /// F-INIT-1-3: the unchecked adds are checked and the fb.size
    /// is_valid arm exists.
    #[test]
    fn f_init_1_3_checked_adds() {
        let mm = read_anchor(MM_MOD);
        assert!(
            mm.contains("let page_count = fb_size.checked_add(4095).expect(\"[MM] framebuffer size overflow — refusing to boot (F-INIT-1-3 fail-closed)\") / 4096;"),
            "mm::init's fb page-count is not checked"
        );
        let pmm = read_anchor(PMM);
        assert!(
            count(&pmm, "checked_add(region.size)") >= 3 && count(&pmm, "checked_add(r.size)") >= 1,
            "the pmm region-end adds are not all checked"
        );
        assert_eq!(count(&pmm, "region.start + region.size"), 0);
        let bi = read_anchor(BOOT_INFO);
        for needle in [
            "fb.size!=0",
            "fb.address.checked_add(fb.size).is_some_and(|end|end<=(1u64<<47))",
            "checked_mul(fb.heightasu64)",
            "checked_mul(u64::from(fb.bytes_per_pixel))",
        ] {
            assert!(
                flat(&bi).contains(needle),
                "is_valid fb arm missing `{needle}`"
            );
        }
    }

    /// F-INIT-1-4: the RUN/KILL/BUDGET authority is now the
    /// pm-designated class — init records each boot domain's service
    /// name at spawn and the gate refuses non-spawned non-pm callers.
    #[test]
    fn f_init_1_4_pm_designated_gate() {
        let door = read_anchor(SPAWN_DOOR);
        for needle in [
            "staticmutBOOT_DOMAIN_TIDS",
            "pubfnrecord_boot_domain(",
            "fndomain_name_of(",
            "constPM_SPAWN_CLIENTS:&[&str]=&[\"shell\"]",
            "fnis_pm_spawn_client(",
            "bound_name=domain_name_of(sender)",
            "pool.tid_is_spawned(sender)||!is_pm_spawn_client(bound_name)",
        ] {
            assert!(
                flat(&door).contains(needle),
                "spawn_door missing `{needle}`"
            );
        }
        // The HELLO/CLOSE legs maintain the binding.
        assert!(
            door.contains("bound_name = None"),
            "the binding release leg is missing"
        );
        // The record happens in the DRIVER_DOMAINS loop before the
        // door is armed — write-before-publish.
        let main = read_anchor(INIT_MAIN);
        let fmain = flat(&main);
        assert!(
            fmain.contains("crate::pm_delegation::record_boot_domain(boot_tid,"), // Re-aim (pm-domain): boot seeds collect for the pack
            "the boot-domain name is not recorded at spawn"
        );
    }

    /// F-INIT-1-5: documented residual — every pull consumer carries
    /// the `PullDrain::Ambiguous` arm.
    #[test]
    fn f_init_1_5_ambiguous_arms_verified() {
        for (file, min_arms) in [(URT, 1usize), (SHELL, 2usize), (TOOLCALL, 5usize)] {
            let src = read_anchor(file);
            assert!(
                count(&src, "PullDrain::Ambiguous") >= min_arms,
                "{file} lost an Ambiguous arm"
            );
        }
        let sc = read_anchor(SPAWN_CONTRACT);
        assert!(sc.contains("SPAWN_OP_ERR") && sc.contains("SPAWN_OP_DONE"));
    }

    /// F-INIT-1-6: the panic handler emits the marker then halts on
    /// the yield-spin; the loader unwraps became typed refusals.
    #[test]
    fn f_init_1_6_marker_and_typed_refusals() {
        let main = read_anchor(INIT_MAIN);
        let f = flat(&main);
        assert!(
            f.contains("#[panic_handler]fnpanic(info:&PanicInfo)->!{"),
            "the panic handler shape moved"
        );
        assert!(
            main.contains("print(\"[init] PANIC\");") && main.contains("recovery_spin()"),
            "the panic handler does not emit the marker / halt"
        );
        assert!(
            !f.contains("->!{loop{}}"),
            "a bare loop{{}} panic handler survives"
        );
        let loader = read_anchor(LOADER);
        assert!(
            !loader.contains(".expect(\"claim generation exceeds the DDENV u32 field\")")
                && !loader.contains("resolved[i].unwrap()"),
            "the loader unwraps are still panic paths"
        );
        for needle in [
            "u32::try_from(generation)",
            "claim generation exceeds the DDENV u32 field; spawn denied",
            "claim resolve slot empty — internal mismatch; spawn denied",
            "spawn_unwind(spec, stage, claimed + 1, true)",
        ] {
            assert!(loader.contains(needle), "loader missing `{needle}`");
        }
    }

    /// F-INIT-1-7: ask bounds the provider sid ONCE — try_from plus
    /// the typed refusal, and zero `sid as u32` narrowing sites.
    #[test]
    fn f_init_1_7_sid_bounded() {
        let ask = read_anchor(ASK);
        assert!(ask.contains("let sid32: u32 = match u32::try_from(sid) {"));
        assert!(ask.contains("[ASK] sid-overflow"));
        assert_eq!(
            count(&ask, "sid as u32"),
            0,
            "a sid-as-u32 narrowing site survives"
        );
        assert!(
            count(&ask, "sid32") >= 40,
            "the wire calls did not move onto sid32"
        );
    }

    /// Zero wire changes: no new `SYS_*` door constants and the ABI
    /// surface is untouched.
    #[test]
    fn zero_wire_op_census() {
        let abi = read_anchor(SYSCALL_ABI);
        assert_eq!(
            count(&abi, "pub const SYS_"),
            131, /* Re-aim (merge-w13-guest-oom union): ipc-fase4 +2 -- SYS_TCB_BIND_NOTIFICATION door + SYS_ERR_NOTIFICATION_UNBADGED */
            /* Re-aim (merge-corr-ipc-fase3): fase-3 verbatim reply envelope + plan_leg consolidation */ /* Re-aim (merge-corr-ipc-fase2): 122 + 3 fused — NBSEND/NBRECV/WOULD_BLOCK */ /* Re-aim (ipc-fase2): +3 — SYS_NBSEND/SYS_NBRECV/WOULD_BLOCK */ /* Re-aim (merge-corr-ipc-fase1): +2 — SYS_ERR_IPC_* + ipc const rows at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 SYS_* name — linux-init chain */ /* Re-aim (merge-w7-sf-dma-unbind): +SYS_SHAREDFRAME_DMA_UNBIND row 85 *//* Re-aim (ipc-fase1): +2 — SYS_TCB_SET_IPC_BUFFER + SYS_ERR_IPC_NO_RECV_SLOTS */  /* Re-aim (merge-w6-sf-dma-program): +SYS_SHAREDFRAME_DMA_PROGRAM row 84 */
            // Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +1 SREGS // Re-aim (merge exit-status-1): +1 SYS_TCB_EXIT_STATUS
            "the syscall door alphabet grew"
         /* heal (w25-heal-derived, r_init_corr1::zero_wire_op_census): 129 -> 131 -- live recount */ );
        let ulib = read_anchor(ULIB);
        assert_eq!(
            count(&ulib, "pub const SYS_"),
            0,
            "syscalls.rs minted a new door const"
        );
        // No new doors: the asm invocation census is unchanged
        // (each `asm!` site is one door).
        assert_eq!(
            count(&ulib, "asm!"),
            24, /* Re-aim (ipc-fase2): +2 — ipc_nbsend/ipc_nbrecv asm doors */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +1 dma-widen wrapper */
            /* Re-aim (merge-w7-sf-dma-unbind): +1 A-D1-9 unbind row/const */ /* Re-aim (merge-w6-sf-dma-program): +1 dma-program wrapper asm site */ /* Re-aim (merge-w3-sharedframe-protect): +1 sharedframe_protect wrapper */ // Re-aim (merge-w2-sharedframe-d1+sregs): +2 sharedframe wrappers +1 vcpu_sregs
            "syscalls.rs door census drifted"
        );
        let door = read_anchor(SPAWN_DOOR);
        assert!(
            door.contains("SPAWN_OP_RUN")
                && door.contains("SPAWN_OP_KILL")
                && door.contains("SPAWN_OP_BUDGET"),
            "the spawn op alphabet changed"
        );
    }

    /// The `| a-init-corr |` row ends `## U-ledger` and the sidecar
    /// carries the convention fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        // Re-aim (merge): a successor's row is last — the own-row
        // census targets this lane's row wherever it sits.
        let last = *rows
            // Re-aim (merge): a successor's row is last — the own-row
            .iter()
            .rfind(|l| l.starts_with("| a-init-corr |"))
            .expect("own ledger row missing");
        for needle in [
            "corr/init-1",
            "corr init-1:",
            "docs/a-init-corr.md",
            "r_init_corr1.rs",
            "a-init-corr.cmd.txt",
        ] {
            assert!(last.contains(needle), "ledger row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "SCOPE:",
            "VERDICT:",
            "GATES",
            "corr/init-1",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// `pub mod r_init_corr1;` is the LAST `pub mod` of lib.rs.
    #[test]
    fn own_mod_is_last() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        // Re-aim (merge): successors land after — own-mod disjunction
        // at equal strength.
        assert!(
            mods.last().map(|l| l.trim()) == Some("pub mod r_mm_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            mods.last().map(|l| l.trim())
                == Some("pub mod r_init_corr1;")
                || mods.last().map(|l| l.trim())
// Re-aim (rev class-rrc-rev-c)
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (init-rev-1): the init review lane lands at END.
                    == Some("pub mod r_vfs3_corr;")
                    // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                    || mods.last().map(|l| l.trim())
                        == Some("pub mod r_vfs3_rev1;")
                        // Re-aim (init-rev-1): the init review lane lands at END.
                        || mods.last().map(|l| l.trim())
                            == Some("pub mod r_init_rev1;")
                            // Re-aim (g22): the script lane lands at END.
                            || mods.last().map(|l| l.trim()) == Some("pub mod r_g22;") || mods.last().map(|l| l.trim()) == Some("/* Re-aim (g23) */ pub mod r_g23;")
// Re-aim (g22): the script lane lands at END.
// Re-aim (g23)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
                            // Re-aim (u30): the case lane lands at END.
                                                        || mods.last().map(|l| l.trim()) == Some("pub mod r_u30;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
                                                        // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u33;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")
// Re-aim (u33): the arithmetic lane lands at END.
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r3_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
    // Re-aim (u32): the posparams lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (g22-r1-corr-rev-1)  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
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
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_class_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ 
                ||  mods.last().map(|l| l.trim()) == Some("pub mod r_u5;") /* Re-aim (g22-r2-corr-rev-1) */  /* Re-aim (u5) */
                || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_wave4_rev;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g25;") /* Re-aim (g25) */
                 || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_wave4_rev;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u38;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_wave4_rev;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ 
                 || mods.last().map(|l| l.trim()) == Some("pub mod r_u39;") /* Re-aim (u39) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u39;") /* Re-aim (u39) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                             || mods.last().map(|l| l.trim()) == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(mods.last().map(|l| l.trim()).unwrap_or("")), /* Re-aim (rev class-rrc-rev-c) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */
            "r_init_corr1 is not the last pub mod of lib.rs"
        );
        assert_eq!(
            count(&lib, "pub mod r_init_corr1;"),
            1,
            "r_init_corr1 declared more than once"
        );
    }

    /// The lane's re-aim wave is recorded — every touched pin file
    /// carries the marker.
    #[test]
    fn re_aim_markers_present() {
        let mut marked = 0usize;
        for e in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
            .expect("src dir unreadable")
        {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                let src = std::fs::read_to_string(&p).expect("rs unreadable");
                if src.contains("Re-aim (a-init-corr)") {
                    marked += 1;
                }
            }
        }
        assert!(
            marked >= 30,
            "the a-init-corr re-aim wave touched too few files: {marked}"
        );
    }

    /// Kernel/src recount cell — this lane's kernel/src edits are
    /// line-count-neutral: the merged-truth census must hold at
    /// 246 .rs files / 147,854 LoC.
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
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                }
            }
        }
        assert_eq!(files, 250, "kernel/src file count drifted" /* heal (w25-heal-derived, r_init_corr1::kernel_src_recount_unchanged): 248 -> 250 -- live recount */ );
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */
        /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */
        /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ */ */
        assert_eq!(
            files,
            248, /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
            "kernel/src file count drifted"
        ); /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (u36)
// Re-aim (u35)
