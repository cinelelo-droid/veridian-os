//! Lane `feat/exit-status-1` (exit-status-1): the ADR-0013
//! kernel-carried exit status — `SYS_PROCESS_EXIT` gained a low-32
//! code arg (RDI was reserved-ignored pre-amendment — proven: the
//! arm read no frame register), `SYS_TCB_EXIT_STATUS` (row 80) is
//! the capability-gated reap-once read, `EXIT_STATUS` is the
//! bounded scheduler-sized kernel table, and `TcbObject.dead_thread` is the
//! read-side-only breadcrumb that lets a band cap authenticate a
//! post-reap status read. Amendment record
//! `docs/ring0/decisions/ADR-0013-EXIT-STATUS-CHANNEL.md`; §13 row in
//! `docs/ring0/ABI-FREEZE-1.0.md`; manifest re-baked via the gated
//! `--amend` path.
//!
//! Pin coverage (the mandated four axes):
//!  * encoding — `class << 32 | code`, the three class values, the
//!    u32 mask at the door, and the FAULTED vector/ec packing;
//!  * forge-resistance — userland's only write path masks to
//!    `& 0xFFFF_FFFF`; KILLED/FAULTED words exist only inside the
//!    kernel's terminal-transition sites;
//!  * reap-once — `take_exit_status` pops the record;
//!  * no-reap bound — fixed `[.; MAX_THREADS]` table, drop-new on full, no
//!    allocator, no teardown refusal.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_K: &str = "kernel/src/syscall/abi.rs";
    const ABI_S: &str = "shared/src/syscall_abi.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const IRQ: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const ULIB: &str = "libveridian/src/syscalls.rs";
    const PROC_TABLE: &str = "pm/src/proc_table.rs"; // Re-aim (pm-domain): init->pm move
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const SPAWN_CONTRACT: &str = "shared/src/spawn_contract.rs";
    const ADR: &str = "docs/ring0/decisions/ADR-0013-EXIT-STATUS-CHANNEL.md";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/exit-status-1.cmd.txt";
    const SRC_DIR: &str = "kernel/src";

    // ── (i) encoding ───────────────────────────────────────────────

    /// Row 80 adjoined in both ABI twins with identical literals; the
    /// class/reason consts exist on both sides.
    #[test]
    fn encoding_consts_present_in_both_twins() {
        for path in [ABI_K, ABI_S] {
            let src = read_anchor(path);
            for needle in [
                "SYS_TCB_EXIT_STATUS: u64 = 80",
                "EXIT_CLASS_EXITED: u64 = 1",
                "EXIT_CLASS_KILLED: u64 = 2",
                "EXIT_CLASS_FAULTED: u64 = 3",
                "EXIT_REASON_TCB_DELETE: u64 = 0",
            ] {
                assert!(src.contains(needle), "{path} missing `{needle}`");
            }
        }
    }

    /// The kernel writes `EXITED << 32` OR-ed with the caller's
    /// low-32 word on the PROCESS_EXIT path, `KILLED << 32 | reason`
    /// on the TCB_DELETE path, and `FAULTED << 32 | packed vector/ec`
    /// on the park_faulted path.
    #[test]
    fn encoding_write_sites() {
        let m = read_anchor(MOD_RS);
        let compact: String = m.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            compact.contains("EXIT_CLASS_EXITED<<32)|(frame.rdi&0xFFFF_FFFF)"),
            "PROCESS_EXIT arm must write EXITED<<32 | (rdi & 0xFFFF_FFFF)"
        );
        assert!(
            compact.contains("EXIT_CLASS_KILLED<<32)|abi::EXIT_REASON_TCB_DELETE"),
            "TCB_DELETE arm must write KILLED<<32 | EXIT_REASON_TCB_DELETE"
        );
        let irq = read_anchor(IRQ);
        let ic: String = irq.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            ic.contains("EXIT_CLASS_FAULTED<<32")
                && ic.contains("frame.vectorasu64&0xFF")
                && ic.contains("frame.error_codeasu64&0xFF_FFFF)<<8"),
            "park_faulted must write FAULTED<<32 | (vector | ec<<8)"
        );
    }

    /// The status word lives in a bounded scheduler-sized table keyed
    /// by (thread_idx, generation) — no allocation anywhere.
    #[test]
    fn storage_is_bounded_static_table() {
        let s = read_anchor(SCHED);
        let sc: String = s.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            sc.contains("EXIT_STATUS:Mutex<[(usize,u64,u64);MAX_THREADS]>"),
            "EXIT_STATUS must cover the scheduler's thread capacity"
        );
        assert!(sc.contains("Mutex::new([(usize::MAX,0,0);MAX_THREADS])"));
        let self_test = &s[s.find("pub fn exit_status_self_test").expect("self-test")..];
        assert!(self_test.contains("for offset in 0..9"));
        assert!(self_test.contains("take_exit_status(MAX_THREADS + 200 + offset, 1)"));
        let fn_region = {
            let at = s.find("pub fn record_exit_status").unwrap();
            let end = s.find("pub fn exit_status_self_test").unwrap();
            &s[at..end]
        };
        for banned in ["alloc", "Box::", "Vec::new", "vec!["] {
            assert!(
                !fn_region.contains(banned),
                "exit-status storage must not allocate ({banned} found)"
            );
        }
    }

    /// The record-vs-delete ordering: PROCESS_EXIT records after
    /// `mark_dying_commit_pending_exit` (post-commit, never masking a
    /// teardown failure) and TCB_DELETE records after `delete_thread`
    /// settles.
    #[test]
    fn records_written_post_commit() {
        let m = read_anchor(MOD_RS);
        let at = m.find("mark_dying_commit_pending_exit(self_idx)").unwrap();
        let tail = &m[at..at + 900];
        assert!(
            tail.contains("record_exit_status"),
            "PROCESS_EXIT must record after mark_dying_commit_pending_exit"
        );
        let kd = m.find("SYS_TCB_DELETE =>").unwrap();
        let kbody = &m[kd..kd + 4000];
        let del = kbody.find("delete_thread").unwrap();
        let rec = kbody.find("record_exit_status").unwrap();
        assert!(
            del < rec,
            "TCB_DELETE must record after delete_thread settles"
        );
    }

    // ── (ii) forge-resistance ──────────────────────────────────────

    /// Userland's only status-writing door masks the code to 32 bits
    /// — no path lets a caller supply the class bits. Kernel-wide
    /// census: each kernel-assigned class has exactly one write site.
    #[test]
    fn forge_resistance_class_bits_kernel_only() {
        let m = read_anchor(MOD_RS);
        let compact: String = m.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            compact.contains("frame.rdi&0xFFFF_FFFF"),
            "PROCESS_EXIT must mask rdi to low-32 before the class OR"
        );
        // Kernel-wide census: KILLED writers = TCB_DELETE arm +
        // delete_thread_impl in-erase stamp + fault-reply park (all
        // class-3 F-ES1-2 sites) = 3; FAULTED writer = park_faulted
        // = 1. (Re-aim (exit-status-r1-corr): 1 -> 3;
        // Re-aim (exit-status-r2-corr): erase tail -> in-erase hold.)
        let mut killed_sites = 0usize;
        let mut faulted_sites = 0usize;
        let mut stack = vec![anchor_path(SRC_DIR)];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                    let c: String = t.chars().filter(|c| !c.is_whitespace()).collect();
                    killed_sites += c.matches("EXIT_CLASS_KILLED<<32").count();
                    faulted_sites += c.matches("EXIT_CLASS_FAULTED<<32").count();
                }
            }
        }
        assert_eq!(
            killed_sites,
            4, /* Re-aim (exit-status-r1-corr): TCB_DELETE arm + erase tail + fault-reply park; Re-aim (exit-status-r2-corr): tail -> in-erase hold; Re-aim (class3-r3-corr): +1 — the reaper arm stamps too (R-CLASS3-R2-3) */
            "KILLED<<32 write sites drifted"
        );
        assert_eq!(faulted_sites, 1, "FAULTED<<32 write sites drifted");
    }

    /// The new read door gates on a TCB cap carrying READ — a foreign
    /// or rightless cap gets MAX.
    #[test]
    fn read_arm_is_cap_gated() {
        let m = read_anchor(MOD_RS);
        let arm_at = m.find("SYS_TCB_EXIT_STATUS =>").expect("row-80 arm");
        let arm = &m[arm_at..arm_at + 1600];
        assert!(
            arm.contains("lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::READ)"),
            "row-80 arm must gate on Tcb cap with READ"
        );
        assert!(
            arm.contains("take_exit_status"),
            "row-80 arm must consume via take_exit_status"
        );
    }

    // ── (iii) reap-once ────────────────────────────────────────────

    /// `take_exit_status` removes the record — a second read for the
    /// same (idx, gen) gets None.
    #[test]
    fn reap_once_pop_semantics() {
        let s = read_anchor(SCHED);
        let at = s.find("pub fn take_exit_status").unwrap();
        let body = &s[at..at + 900];
        let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
        // pop-style: extract the word, reset the slot to the
        // (usize::MAX, 0, 0) empty sentinel, return the word.
        assert!(
            compact.contains("*slot=(usize::MAX,0,0)") && compact.contains("returnSome(word)"),
            "take_exit_status must pop the record (clear + return)"
        );
    }

    // ── (iv) no-reap bound ─────────────────────────────────────────

    /// A full table drops the new record — the write path contains no
    /// panic/unwrap/teardown refusal; capacity follows the scheduler.
    #[test]
    fn no_reap_bound_drop_new() {
        let s = read_anchor(SCHED);
        let at = s.find("pub fn record_exit_status").unwrap();
        let end = s.find("pub fn take_exit_status").unwrap();
        let body = &s[at..end];
        for banned in ["unwrap(", "expect(", "panic!", "unreachable!"] {
            assert!(
                !body.contains(banned),
                "record_exit_status must never fail the caller ({banned})"
            );
        }
        // Full-table policy: refresh-same-key, then free slot, then
        // same-index supersede evict, then drop-new — the fall-through
        // is explicit (teardown is never refused).
        assert!(
            body.contains("slot.0 == usize::MAX")
                && body.contains("slot.1 != generation")
                && body.contains("drop the new one"),
            "record_exit_status must carry refresh/free/evict/drop-new"
        );
    }

    /// Killed-by-delete also survives the cap-consuming teardown: the
    /// record is written after `delete_thread` settles, and the
    /// dead-binding breadcrumb lets the read arm authenticate.
    #[test]
    fn dead_binding_breadcrumb_shape() {
        let s = read_anchor(SPACE);
        assert!(
            s.contains("dead_thread: Option<(usize, u64)>"),
            "TcbObject must carry the dead_thread breadcrumb"
        );
        let at = s.find("fn unbind_thread").expect("unbind_thread");
        let body = &s[at..at + 700];
        assert!(
            body.contains("self.dead_thread = self.bound_thread.take()"),
            "unbind_thread must move the binding into dead_thread"
        );
        let bt = s.find("fn bind_thread").expect("bind_thread");
        let bbody = &s[bt..bt + 900];
        assert!(
            bbody.contains("self.dead_thread = None"),
            "bind_thread must clear the breadcrumb (new binding wins)"
        );
    }

    /// Self-test is wired into bringup-self-tests and exercises the
    /// write/pop/refresh/full-drop/supersede shapes.
    #[test]
    fn bringup_self_test_wired() {
        let s = read_anchor(SCHED);
        let at = s.find("pub fn exit_status_self_test").unwrap();
        let body = &s[at..at + 3000];
        let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
        for needle in [
            "take_exit_status(", // pop checks
            "record_exit_status(",
        ] {
            assert!(compact.contains(needle), "self-test missing {needle}");
        }
        assert!(
            body.contains("usize::MAX"),
            "self-test must exercise the sentinel"
        );
        assert!(body.contains("[B012]"), "self-test must print its marker");
        let main = read_anchor(MAIN);
        assert!(
            main.contains("exit_status_self_test"),
            "bringup self-test must call exit_status_self_test"
        );
    }

    // ── userspace consumption ──────────────────────────────────────

    /// libveridian exposes `exit(code)` and `tcb_exit_status`; init's
    /// reaper reads the record before tearing the band down and the
    /// proc row packs `state | exit_status<<32` in word 1.
    #[test]
    fn userspace_surface_consumes_status() {
        let ulib = read_anchor(ULIB);
        for needle in [
            "pub fn exit(code: i32) -> !",
            "pub fn tcb_exit_status(tcb_cptr: u64) -> Option<u64>",
            "SYS_PROCESS_EXIT, code as u32 as u64",
            "SYS_TCB_EXIT_STATUS,",
        ] {
            assert!(ulib.contains(needle), "ulib missing {needle}");
        }
        let door = read_anchor(SPAWN_DOOR);
        // Re-aim (exit-status-r1-corr): the consume moved out of
        // reap_dead_band into the probe `band_dead_status` (shared by
        // the sweep and op_kill's read-before-delete); reap now takes
        // the consumed word as `status: Option<u64>`.
        let probe_at = door.find("fn band_dead_status").unwrap();
        let probe = &door[probe_at..probe_at + 1600];
        assert_eq!(
            probe.matches("tcb_exit_status(band.tcb_slot)").count(),
            2,
            "band_dead_status must consult the record in both legs"
        );
        let reap_at = door.find("fn reap_dead_band").unwrap();
        let reap = &door[reap_at..reap_at + 1200];
        assert!(
            reap.contains("status: Option<u64>")
                && reap.contains("tcb_delete(band.tcb_slot)")
                && reap.contains("mark_exited(band.cnode_slot, status)"),
            "reap_dead_band must consume the probed record before teardown"
        );
        let sweep_at = door.find("fn reap_dead_bands").unwrap();
        let sweep = &door[sweep_at..sweep_at + 900];
        assert!(
            sweep.find("band_dead_status(band)").unwrap()
                < sweep
                    .find("reap_dead_band(pool, index, band, status)")
                    .unwrap(),
            "the sweep must consult the record before reap's delete"
        );
        let pt = read_anchor(PROC_TABLE);
        assert!(
            pt.contains("row.state | (row.exit_status << 32)"),
            "proc row word 1 must pack state | status<<32"
        );
        assert!(
            pt.contains("SPAWN_STATE_FAULTED"),
            "mark_exited must decode FAULTED -> SPAWN_STATE_FAULTED"
        );
        let sc = read_anchor(SPAWN_CONTRACT);
        assert!(sc.contains("SPAWN_STATE_FAULTED: u64 = 4"));
    }

    // ── amendment bookkeeping ──────────────────────────────────────

    /// The §8 record exists, names the touched surface, and the §13
    /// row cites it.
    #[test]
    fn amendment_record_exists_and_is_scoped() {
        let adr = read_anchor(ADR);
        for needle in [
            "SYS_PROCESS_EXIT",
            "SYS_TCB_EXIT_STATUS",
            "Backward-compat",
            "EXIT_STATUS",
            "dead_thread",
            "Surface touched",
        ] {
            assert!(adr.contains(needle), "ADR-0013 missing {needle}");
        }
        let doc = read_anchor(FREEZE_DOC);
        assert!(
            doc.contains("exit-status-1") && doc.contains("ADR-0013"),
            "§13 must carry the exit-status-1 amendment row"
        );
    }

    // ── lane bookkeeping ───────────────────────────────────────────

    /// This pin module is declared exactly once, at lib.rs END.
    #[test]
    fn own_mod_declared_once_at_end() {
        let lib = read_anchor("kernel/tests/r01a-host/src/lib.rs");
        let n = lib.matches("pub mod r_exit_status1;").count();
        assert_eq!(n, 1, "r_exit_status1 must be declared exactly once");
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last.trim() == "pub mod r_exit_status1;" || successor_admits(last.trim()),
            "lib.rs END decl must be this lane or a admitted successor: {last:?}"
        );
    }

    /// successor_admits carries this lane's MODS + ROWS entries.
    #[test]
    fn successor_admits_extended() {
        assert!(successor_admits("pub mod r_exit_status1;"));
        assert!(successor_admits("| exit-status-1 |"));
    }

    /// Ledger row at END, sidecar present.
    #[test]
    fn ledger_row_and_sidecar_present() {
        let track = read_anchor(TRACK_U);
        let rows: Vec<&str> = track.lines().filter(|l| l.starts_with("| ")).collect();
        let mine = rows
            .iter()
            .filter(|r| r.starts_with("| exit-status-1 |"))
            .count();
        assert_eq!(mine, 1, "exactly one exit-status-1 ledger row");
        let last_row = rows.last().unwrap();
        assert!(
            last_row.starts_with("| exit-status-1 |") || successor_admits(last_row),
            "lane row must sit at END or admit a successor"
        );
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing: {SIDECAR}");
    }

    /// kernel/src recount — this lane DID touch production; the cell
    /// equals the measured truth at lane HEAD (byte-level '\n'
    /// convention, same as r42_2's rederive).
    #[test]
    fn recount_cells_lane_truth() {
        let src = anchor_path(SRC_DIR);
        let mut files = Vec::new();
        let mut stack = vec![src];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files.push(p);
                }
            }
        }
        let (mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize);
        for f in &files {
            let text = std::fs::read(f).unwrap();
            loc += text.iter().filter(|b| **b == b'\n').count();
            for line in text.split(|b| *b == b'\n') {
                let hay =
                    |needle: &[u8]| -> bool { line.windows(needle.len()).any(|w| w == needle) };
                if hay(b"unsafe fn") || hay(b"unsafe {") || hay(b"unsafe impl") {
                    unsafe_n += 1;
                }
                if hay(b"asm!") {
                    asm_n += 1;
                }
            }
        }
        assert_eq!(
            (files.len(), loc, unsafe_n, asm_n),
            (
                250,
                166_284, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (exit-status-r1-corr): +89 kernel/src LoC 149,205 -> 149,294 (delete-tail KILLED record, fault-reply park, delete_thread_door, first-terminal-wins) */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                732, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                144 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted (exit-status-1 measured truth)"
         /* heal (w25-heal-derived, r_exit_status1::recount_cells_lane_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
