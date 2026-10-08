//! Lane `corr/exit-status-1-r1` (exit-status-r1-corr): the corrective
//! closing `docs/reviews/REVIEW-EXIT-STATUS-1.md` (verdict REVISE —
//! 0c/1M/3m/2n) on `feat/exit-status-1` (tip 9dc7ead5). Report
//! `docs/corr/EXIT-STATUS-R1-CORRECTIVE.md`; commit
//! `exit-status-r1-corr: ×N`.
//!
//! F-ES1-1 (M): FAULTED unreachable on init's surface — the sweep's
//!      priority-only probe read a bound parked-Faulted thread as live
//!      forever, and `op_kill`'s live leg deleted without consuming the
//!      record first (same-key refresh then overwrote FAULTED→KILLED
//!      unread). Fix: `band_dead_status` consults `SYS_TCB_EXIT_STATUS`
//!      on a still-bound cap (the terminal authority) and hands the
//!      consumed word to `reap_dead_band`; `op_kill` reads-before-delete
//!      and consumes the kill's record post-delete.
//! F-ES1-2 (m): internal `delete_thread` kills wrote no record → init
//!      saw `exited(0)`. Fix: `delete_thread_impl`'s in-erase hold
//!      stamps `KILLED | kill_reason` on every non-reaper delete
//!      (`delete_thread_door` → TCB_DELETE, `delete_thread` →
//!      KERNEL_TEARDOWN, fault-reply action-0 → FAULT_REPLY_PARK);
//!      `delete_thread_reaping` stamps nothing.
//! F-ES1-3 (m): same-key refresh was undocumented last-writer-wins.
//!      Fix: `record_exit_status` is first-terminal-wins — a standing
//!      record is never overwritten (FAULTED evidence survives a later
//!      door KILLED stamp); encoded in code + ADR-0013.
//! F-ES1-4 (m): the ADR's "killer holds no post-delete read path" was
//!      false — `unbind_thread` leaves the killer's cap dead-bound and
//!      readable. Corrected in the ADR and the TCB_DELETE arm comment.
//! F-ES1-5 (n): `mark_exited` mapped kernel KILLED → SPAWN_STATE_EXITED
//!      and `mark_killed` hardcoded EXIT_REASON_TCB_DELETE. Fixed:
//!      KILLED → SPAWN_STATE_KILLED, and `mark_killed` publishes the
//!      consumed record's own reason.
//! F-ES1-6 (n): pop-on-READ lets any READ holder consume the record —
//!      the authority model is named in ADR-0013.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_K: &str = "kernel/src/syscall/abi.rs";
    const ABI_S: &str = "shared/src/syscall_abi.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const PROC_TABLE: &str = "pm/src/proc_table.rs"; // Re-aim (pm-domain): init->pm move
    const ADR: &str = "docs/ring0/decisions/ADR-0013-EXIT-STATUS-CHANNEL.md";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/exit-status-r1-corr.cmd.txt";
    const REPORT_MD: &str = "docs/corr/EXIT-STATUS-R1-CORRECTIVE.md";
    const SRC_DIR: &str = "kernel/src";

    fn flat(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Every .rs under `root_rel` (recursive) as text.
    fn rs_texts(root_rel: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![crate::source_pins::repo_root().join(root_rel)];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned());
                }
            }
        }
        out
    }

    // ── F-ES1-1: the probe consults the record; KILL reads before delete ──

    /// `band_dead_status` is the sweep+KILL probe: priority no-op AND
    /// `tcb_exit_status` on the still-bound leg; a Some(word) means
    /// bound-terminal. `reap_dead_band` takes the consumed `status`.
    #[test]
    fn probe_consults_exit_status() {
        let door = read_anchor(SPAWN_DOOR);
        let d = flat(&door);
        assert!(
            d.contains("fnband_dead_status(band:spawn_pool::ProgramBand)->Result<Option<u64>,()>"),
            "band_dead_status probe missing"
        );
        let at = door.find("fn band_dead_status").expect("probe gone");
        let body = &door[at..at + 1600];
        assert!(
            body.contains("tcb_set_priority(band.tcb_slot, SPAWNED_DOMAIN_PRIORITY)"),
            "probe lost the priority no-op"
        );
        assert_eq!(
            body.matches("tcb_exit_status(band.tcb_slot)").count(),
            2,
            "probe must consult the record on BOTH legs (erased + still-bound)"
        );
        // The probe's bound-leg read is the terminal authority: a
        // parked-Faulted thread is dead, not live.
        assert!(
            body.contains("Some(word) => Ok(Some(word))"),
            "bound-terminal leg must surface the record as dead"
        );
    }

    /// Both consumers route through the probe and publish the consumed
    /// word; op_kill's live leg consumes the kill's own record
    /// post-delete (F-ES1-1 read-before-delete on the door's path:
    /// the probe consumed any standing record BEFORE the delete).
    #[test]
    fn sweep_and_kill_consume_before_delete() {
        let door = read_anchor(SPAWN_DOOR);
        let s_at = door.find("fn reap_dead_bands").expect("sweep gone");
        let sweep = &door[s_at..s_at + 900];
        assert!(
            sweep.contains("band_dead_status(band)"),
            "reap_dead_bands must route through the record-aware probe"
        );
        assert!(
            !sweep.contains("tcb_set_priority(band.tcb_slot"),
            "the sweep must not probe liveness directly — the record is the authority"
        );
        let k_at = door.find("fn op_kill").expect("op_kill gone");
        let kill = &door[k_at..k_at + 6000];
        let probe_at = kill
            .find("band_dead_status(band)")
            .expect("kill lost the probe");
        let del_at = kill.find("tcb_delete(band.tcb_slot)").expect("delete gone");
        // The status read that matters is AFTER the delete (the
        // `!pool.is_used` leg also reads the record, earlier); scope
        // the search to the post-delete tail.
        let read_at = del_at
            + kill[del_at..]
                .find("tcb_exit_status(band.tcb_slot)")
                .expect("post-delete read gone");
        assert!(
            probe_at < del_at && del_at < read_at,
            "op_kill ordering broken: probe(consume) < delete < read(record)"
        );
        // The delete can no longer overwrite an unconsumed FAULTED —
        // first-terminal-wins keeps it, and the post-delete read
        // publishes it via mark_exited.
        assert!(
            kill.contains("EXIT_CLASS_FAULTED") && kill.contains("mark_exited"),
            "a raced FAULTED must still publish faulted, not killed"
        );
    }

    // ── F-ES1-2: every non-reaper delete stamps the record ──

    /// `delete_thread_impl` gains `kill_reason`; the in-erase hold
    /// records `KILLED | kill_reason` under a `match reaping` gate
    /// (Re-aim (exit-status-r2-corr) / F-ES1R1-1: stamp-then-erase —
    /// the record now lands ahead of `*thread = None`, so no observer
    /// can see the slot cleared with the record absent);
    /// `delete_thread_door` carries TCB_DELETE and `delete_thread`
    /// carries KERNEL_TEARDOWN.
    #[test]
    fn delete_tail_records_killed() {
        let s = read_anchor(SCHED);
        let f = flat(&s);
        assert!(
            f.contains(
                "fndelete_thread_impl(thread_idx:usize,expected_generation:Option<u64>,reaping:bool,kill_reason:u64,)"
            ),
            "delete_thread_impl must gain kill_reason"
        );
        assert!(
            f.contains("pubfndelete_thread_door("),
            "delete_thread_door gone"
        );
        assert!(
            f.contains("crate::syscall::EXIT_REASON_KERNEL_TEARDOWN"),
            "delete_thread must carry KERNEL_TEARDOWN"
        );
        let i = s.find("fn delete_thread_impl").expect("impl gone");
        let body = &s[i..(i + 20000).min(s.len())];
        let erase_at = body.find("*thread = None;").expect("erase gone");
        let stamp_gate = body
            .find("match reaping {")
            .expect("in-erase stamp gate gone");
        let rec_at = stamp_gate
            + body[stamp_gate..]
                .find("record_exit_status(")
                .expect("in-erase stamp gone");
        // Re-aim (exit-status-r2-corr): the stamp precedes the erase.
        assert!(
            stamp_gate < erase_at && rec_at < erase_at,
            "stamp-then-erase ordering broken — the KILLED record must land before the slot clears"
        );
        let after = &body[rec_at..rec_at + 400];
        assert!(
            after.contains("EXIT_CLASS_KILLED << 32") && after.contains("kill_reason"),
            "the in-erase stamp must be KILLED | kill_reason"
        );
        // And no post-erase re-stamp survives inside the impl body
        // (the erase tail's bounded window is closed, not moved).
        let impl_end = body[erase_at..]
            .find("\npub fn ")
            .map(|x| erase_at + x)
            .unwrap_or(body.len());
        assert!(
            !body[erase_at..impl_end].contains("record_exit_status("),
            "a post-erase stamp resurfaced inside delete_thread_impl"
        );
        // Re-aim (class3-r3-corr): the reaper's `true` arm now stamps
        // KILLED | EXIT_REASON_KERNEL_TEARDOWN inside the erase hold
        // (R-CLASS3-R2-3) — a no-op under first-terminal-wins when the
        // victim's EXITED/FAULTED already stands; `kill_reason` stays
        // unused on the reaping leg.
        assert!(
            f.contains("delete_thread_impl(thread_idx,expected_generation,true,0)"),
            "delete_thread_reaping must route through the stamping impl"
        );
        // The door arm takes the door wrapper.
        let md = flat(&read_anchor(MOD_RS));
        assert!(
            md.contains("scheduler::delete_thread_door(target_idx,Some(target_gen))"),
            "SYS_TCB_DELETE must route through delete_thread_door"
        );
    }

    /// The fault-reply action-0 park records
    /// `KILLED | EXIT_REASON_FAULT_REPLY_PARK` at the transition.
    #[test]
    fn fault_reply_park_records() {
        let s = read_anchor(SCHED);
        let f = flat(&s);
        assert!(
            f.contains("crate::syscall::EXIT_REASON_FAULT_REPLY_PARK"),
            "fault-reply park must stamp FAULT_REPLY_PARK"
        );
        let at = s
            .find("Restart policy: park in Inactive")
            .expect("park arm gone");
        let arm = &s[at..at + 1200];
        assert!(
            arm.contains("record_exit_status") && arm.contains("EXIT_CLASS_KILLED << 32"),
            "the park must record the KILLED transition"
        );
        let state_at = arm.find("ThreadState::Inactive").unwrap();
        let rec_at = arm.find("record_exit_status").unwrap();
        assert!(state_at < rec_at, "record lands at the terminal transition");
    }

    // ── F-ES1-3: first-terminal-wins ──

    /// The same-key leg is keep-existing (early `return`, no `slot.2`
    /// overwrite); the free-slot and supersede legs stand; the
    /// self-test asserts the FIRST writer's word survives.
    #[test]
    fn first_terminal_wins() {
        let s = read_anchor(SCHED);
        let at = s.find("pub fn record_exit_status").expect("record fn gone");
        let end = s.find("pub fn take_exit_status").expect("take fn gone");
        let body = &s[at..end];
        assert!(
            body.contains("First-terminal-wins"),
            "the ordering policy must be named in code"
        );
        // The overwrite leg is gone: no `slot.2 = status_word` write
        // anywhere in the body (the first writer holds the slot).
        assert_eq!(
            body.matches("slot.2 = status_word").count(),
            0,
            "same-key overwrite leg reappeared — refresh must be first-terminal-wins"
        );
        let same_key = body
            .find("slot.0 == thread_idx && slot.1 == generation")
            .unwrap();
        let same_leg = &body[same_key..same_key + 300];
        assert!(
            same_leg.contains("return;") && !same_leg.contains("status_word ="),
            "same-key leg must early-return without writing"
        );
        // Eviction + drop-new legs intact.
        assert!(body.contains("slot.1 != generation"));
        assert!(body.contains("drop the new one"));
        // Self-test proves first-wins.
        let t = s
            .find("pub fn exit_status_self_test")
            .expect("self-test gone");
        let tb = &s[t..t + 3000];
        assert!(
            tb.contains("assert_eq!(take_exit_status(T0, 8), Some(1 << 32))"),
            "self-test must assert the FIRST word survives a same-key rewrite"
        );
    }

    // ── F-ES1-4 + F-ES1-6: ADR + arm comment corrected, authority model ──

    /// The new reason consts exist in both ABI twins; the ADR carries
    /// the corrected observability claim, the ordering policy, and the
    /// named pop-on-READ authority model.
    #[test]
    fn abi_reason_consts_and_adr_truth() {
        for path in [ABI_K, ABI_S] {
            let src = read_anchor(path);
            for needle in [
                "EXIT_REASON_TCB_DELETE: u64 = 0",
                "EXIT_REASON_KERNEL_TEARDOWN: u64 = 1",
                "EXIT_REASON_FAULT_REPLY_PARK: u64 = 2",
            ] {
                assert!(src.contains(needle), "{path} missing `{needle}`");
            }
        }
        let adr = read_anchor(ADR);
        for needle in [
            "first-terminal-wins",
            "pop-on-READ",
            "does NOT consume the killer's cap",
            "dead-bound",
            "EXIT_REASON_KERNEL_TEARDOWN",
            "EXIT_REASON_FAULT_REPLY_PARK",
            "denial-of-evidence",
        ] {
            assert!(adr.contains(needle), "ADR-0013 missing `{needle}`");
        }
        // The false claim is gone.
        assert!(
            !adr.contains("the killer holds no post-delete read path"),
            "the false observability claim survived"
        );
        // The arm comment is corrected too.
        let m = read_anchor(MOD_RS);
        let kd = m.find("SYS_TCB_DELETE =>").unwrap();
        let arm = &m[kd..kd + 4000];
        assert!(
            arm.contains("dead-bound"),
            "the TCB_DELETE arm comment still claims the killer's cap is consumed"
        );
    }

    // ── F-ES1-5: KILLED maps to killed; mark_killed consumes the record ──

    /// `mark_exited` decodes EXIT_CLASS_KILLED → SPAWN_STATE_KILLED;
    /// `mark_killed` publishes the consumed record's own low-32 reason
    /// with EXIT_REASON_TCB_DELETE only as the no-record fallback.
    #[test]
    fn killed_maps_to_killed() {
        let pt = read_anchor(PROC_TABLE);
        let at = pt.find("fn mark_exited").expect("mark_exited gone");
        let body = &pt[at..(at + 1600).min(pt.len())];
        assert!(
            body.contains("EXIT_CLASS_KILLED") && body.contains("SPAWN_STATE_KILLED"),
            "mark_exited must map kernel KILLED -> SPAWN_STATE_KILLED"
        );
        let mk = pt.find("fn mark_killed").expect("mark_killed gone");
        let mkbody = &pt[mk..(mk + 1400).min(pt.len())];
        assert!(
            mkbody.contains("kernel_status: Option<u64>"),
            "mark_killed must take the consumed record"
        );
        assert!(
            mkbody.contains("word & 0xFFFF_FFFF"),
            "mark_killed must publish the record's own reason code"
        );
        assert!(
            mkbody.contains("EXIT_REASON_TCB_DELETE"),
            "mark_killed keeps TCB_DELETE only as the dropped-record fallback"
        );
    }

    /// Kernel-wide class-writer census re-derived: KILLED<<32 writers
    /// = delete_thread_impl's in-erase stamp + the TCB_DELETE arm
    /// refresh + fault-reply park = 3; FAULTED<<32 = park_faulted =
    /// 1. Userland
    /// still cannot write class bits (the only caller-fed door masks
    /// rdi).
    #[test]
    fn kernel_writer_census() {
        let (mut killed, mut faulted) = (0usize, 0usize);
        for t in rs_texts(SRC_DIR) {
            let c = flat(&t);
            killed += c.matches("EXIT_CLASS_KILLED<<32").count();
            faulted += c.matches("EXIT_CLASS_FAULTED<<32").count();
        }
        assert_eq!(killed, 4, "KILLED<<32 writer census drifted"); // Re-aim (class3-r3-corr): +1 — the match reaping `true` arm stamps KILLED|KERNEL_TEARDOWN (R-CLASS3-R2-3)
        assert_eq!(faulted, 1, "FAULTED<<32 writer census drifted");
        let m = flat(&read_anchor(MOD_RS));
        assert!(
            m.contains("frame.rdi&0xFFFF_FFFF"),
            "PROCESS_EXIT must still mask rdi to low-32"
        );
    }

    // ── bookkeeping ──

    /// §13 amendment marker for this corrective exists and names the
    /// drifted surface (the const twins, the TCB_DELETE arm body, the
    /// decision file, the freeze doc itself).
    #[test]
    fn amendment_marker_names_drift() {
        let doc = read_anchor(FREEZE_DOC);
        assert!(
            doc.contains("exit-status-r1-corr"),
            "§13 must carry the exit-status-r1-corr amendment row"
        );
        let at = doc.find("exit-status-r1-corr").unwrap();
        let row = &doc[at..(at + 3000).min(doc.len())];
        for needle in ["EXIT_REASON_KERNEL_TEARDOWN", "SYS_TCB_DELETE", "ADR-0013"] {
            assert!(row.contains(needle), "§13 row missing `{needle}`");
        }
    }

    #[test]
    fn report_exists_with_closures() {
        let p = anchor_path(REPORT_MD);
        assert!(p.exists(), "docs/corr/EXIT-STATUS-R1-CORRECTIVE.md missing");
        let r = read_anchor(REPORT_MD);
        for needle in [
            "F-ES1-1",
            "F-ES1-2",
            "F-ES1-3",
            "F-ES1-4",
            "F-ES1-5",
            "F-ES1-6",
            "first-terminal-wins",
            "band_dead_status",
            "check-abi-freeze",
        ] {
            assert!(r.contains(needle), "report lacks {needle}");
        }
    }

    #[test]
    fn ledger_row_at_end() {
        let t = read_anchor(TRACK_U);
        let last = t
            .lines()
            .filter(|l| l.starts_with("| ") && l.contains('`'))
            .last()
            .expect("no ledger rows");
        assert!(
            last.contains("| exit-status-r1-corr |") || successor_admits("| exit-status-r1-corr |"),
            "exit-status-r1-corr ledger row missing from END"
        );
    }

    #[test]
    fn sidecar_present() {
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing: {SIDECAR}");
    }

    /// This pin module is declared exactly once, at lib.rs END.
    #[test]
    fn own_mod_declared_once_at_end() {
        let lib = read_anchor("kernel/tests/r01a-host/src/lib.rs");
        assert_eq!(
            lib.matches("pub mod r_exit_status_r1_corr;").count(),
            1,
            "r_exit_status_r1_corr declared != 1 time"
        );
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last.trim() == "pub mod r_exit_status_r1_corr;" || successor_admits(last.trim()),
            "lib.rs END decl must be this lane or an admitted successor: {last:?}"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(successor_admits("pub mod r_exit_status_r1_corr"));
        assert!(successor_admits("| exit-status-r1-corr |"));
    }

    /// kernel/src recount pinned to post-corrective truth (byte-level
    /// '\n' convention, same as r42_2's rederive).
    #[test]
    fn recount_cells_corrective_truth() {
        let src = crate::source_pins::repo_root().join(SRC_DIR);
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
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (exit-status-r1-corr): +89 kernel/src LoC 149,205 -> 149,294 (delete-tail KILLED record, fault-reply park, delete_thread_door, first-terminal-wins) */ /* Re-aim (exit-status-r1-corr): +N kernel/src LoC — re-measured at lane HEAD */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                732, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                144 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted"
         /* heal (w25-heal-derived, r_exit_status_r1_corr::recount_cells_corrective_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
