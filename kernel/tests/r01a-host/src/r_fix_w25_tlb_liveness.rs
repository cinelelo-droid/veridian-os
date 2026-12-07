//! KERNEL-FIX LANE -- `w25-fix-tlb-liveness` (branched off
//! `origin/wave1/integration` tip `53d07ad01`, the merge of the
//! rev-w25-fix-component-parser record PR #759): heals F-TLB-1..8 from
//! `docs/tracku/AUDIT_TLB_LIVENESS_W1.md` (findings rows under
//! `### audit-tlb-liveness` in `docs/tracku/AUDIT_FINDINGS.md`). The
//! audit verdict was 0C/0M/1m/7n -- every defect fails closed
//! (availability only, never stale translations), so this lane heals
//! the bookkeeping without touching the single-request protocol's
//! correctness core.
//!
//! F-TLB-1 (m) -- the `Completed` terminal store now rides the
//! coordinator hold on both flush arms: `REQUEST_STATE.store(...)`
//! lands before `drop(_serial)`, so a preempted initiator can no
//! longer clobber a successor's Published/IpisSent/WaitingForAcks
//! state into a guaranteed spurious TimedOut.
//! F-TLB-2 (n) -- `PUBLISH_SEQ` is a publication seqlock: odd while
//! `drive_shootdown` rewrites the request fields, even once
//! `Published` lands. The handler samples it, re-reads it after the
//! (state, id, mask) field reads, and re-verifies the live-state gate
//! -- a torn pair from a straddling IPI can no longer OR a stale bit
//! into a successor's strict-equality ACKNOWLEDGED_MASK.
//! F-TLB-3 (n) -- a mid-loop `send_tlb_shootdown_ipi` failure stores
//! `ShootdownState::Faulted` before propagating the error, so the
//! request never dangles Published-and-handler-acceptable.
//! F-TLB-4 (n) -- `publish_pending_vspace`, `publish_active_vspace`,
//! `synchronize_current_vspace`, and `vspace_recorded_live` are all
//! bounded at `MAX_ONLINE_TLB_CPUS`: dead slots 4..7 of the wider
//! tracked arrays can no longer record a PENDING that pins a vspace
//! against destroy forever.
//! F-TLB-5 (n) -- the remote-ack wait is a TSC deadline
//! (`TLB_ACK_DEADLINE_TSC`, `read_ordered_tsc`), not a machine-speed
//! spin count, and each target that missed it is quarantined:
//! `mark_tlb_cpu_offline` clears the ONLINE bit (the send mask stops
//! targeting it) and records the eviction in `QUARANTINED_TLB_CPUS`.
//! ACTIVE/PENDING records deliberately stay -- fail-closed evidence.
//! F-TLB-6 (n) -- `ShootdownModel` is a production twin: `ipis_sent`
//! and `waiting_for_acks` mirror the two real stores, `acknowledge`
//! accepts the whole live window and re-fired acks OR idempotently
//! (no `DuplicateAck`), `complete` carries the live-state gate, and
//! `fault` mirrors the send-failure store. The four lib.rs model
//! tests were re-aimed to drive the production sequence.
//! F-TLB-7 (n) -- the 256-entry `tlb_stale` sweep is deferred:
//! `arm_stale_sweep` records the completed shootdown's root in the
//! `PENDING_STALE_SWEEPS` ring, `drain_stale_sweeps` runs the marks
//! from the publish paths (always outside `PAGE_TABLE_EDIT_LOCK` and
//! `TLB_COORDINATOR`), and the dispatch consult
//! `stale_sweep_pending_for` next to `tlb_stale` closes the
//! arm..drain window by force-flushing the pending root.
//! F-TLB-8 (n) -- the non-topology build claims dense TLB indices:
//! `APIC_TO_TLB_INDEX`/`NEXT_TLB_CPU_INDEX` map a raw APIC id to a
//! slot at registration, `TLB_INDEX_TO_APIC` resolves it back in the
//! send loop, and `current_cpu_index` fails closed on `usize::MAX`
//! for an unregistered CPU.
//!
//! Evidence: `kernel/logs/fix-tlb-liveness/` (own-pins log +
//! cargo-check x2 + abi-freeze + audit-module expected-red tail).
//! Lane doc `docs/tracku/FIX_W25_TLB_LIVENESS.md`; sidecar
//! `kernel/logs/solo-integration/fix-tlb-liveness.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_tlb_liveness.rs";
    /// The lane's own records head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "cc8c928bc";
    const BASE: &str = "53d07ad01";
    const TLB_RS: &str = "kernel/src/mm/tlb.rs";
    const PROTO_RS: &str = "kernel/src/mm/tlb_protocol.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const MOD_RS: &str = "kernel/src/mm/mod.rs";
    const SMP_RS: &str = "kernel/src/arch/x86_64/smp.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_TLB_LIVENESS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-tlb-liveness.cmd.txt";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// `code` with `//` line comments stripped (a needle scan must
    /// not trip on prose the author wrote).
    fn code_only(code: &str) -> String {
        code.lines()
            .map(|l| l.split("//").next().unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Byte offset of `needle` in `text`.
    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// First line carrying `needle` (1-based).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `(start, end)` line numbers of the window opening at the
    /// line carrying `open` .. the line before the line carrying
    /// `next` -- the sibling-window idiom.
    fn fn_window(text: &str, open: &str, next: &str) -> (usize, usize) {
        let start = line_idx(text, open);
        let end = line_idx(text, next);
        assert!(start < end, "window inverted: {open} .. {next}");
        (start, end)
    }

    /// The raw (unstripped) text of the window.
    fn window_text(text: &str, open: &str, next: &str) -> String {
        let (start, end) = fn_window(text, open, next);
        text.lines()
            .skip(start - 1)
            .take(end - start)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-TLB-1: the terminal store rides the coordinator hold.

    /// Both flush arms store `Completed` BEFORE `drop(_serial)`; the
    /// post-release store that could clobber a successor's live state
    /// is gone.
    #[test]
    fn fix_tlb1_completed_store_in_coordinator_hold() {
        let tlb = read_anchor(TLB_RS);
        assert!(
            !tlb.contains(
                "drop(_serial);\n            REQUEST_STATE.store(ShootdownState::Completed as u8, Ordering::Release);"
            ),
            "F-TLB-1: the post-release Completed store survives"
        );
        assert_eq!(
            tlb.matches(
                "REQUEST_STATE.store(ShootdownState::Completed as u8, Ordering::Release);\n            drop(_serial);"
            )
            .count(),
            2,
            "both Ok arms must store Completed inside the coordinator hold"
        );
    }

    // === F-TLB-2: the handler reads the request under a seqlock.

    /// `PUBLISH_SEQ` brackets the publish (odd while writing, even
    /// once sealed); the handler bails on an odd or moved sequence
    /// and re-verifies the live-state gate, so a torn (state, id,
    /// mask) pair can never ack into a successor's mask.
    #[test]
    fn fix_tlb2_handler_epoch_seqlocked() {
        let tlb = read_anchor(TLB_RS);
        assert!(
            tlb.contains("static PUBLISH_SEQ: AtomicU64 = AtomicU64::new(0);"),
            "PUBLISH_SEQ seqlock missing"
        );
        let drive = window_text(&tlb, "fn drive_shootdown(", "/// IPI context:");
        assert_eq!(
            drive.matches("PUBLISH_SEQ.fetch_add").count(),
            2,
            "the publish must bump PUBLISH_SEQ odd (open) and even (seal)"
        );
        let handler = window_text(
            &tlb,
            "pub fn handle_tlb_shootdown_ipi()",
            "fn local_invalidate(",
        );
        assert!(
            handler.contains("let seq = PUBLISH_SEQ.load(Ordering::Acquire);"),
            "the handler does not snapshot the publish sequence"
        );
        assert!(
            handler.contains("if PUBLISH_SEQ.load(Ordering::Acquire) != seq {"),
            "the handler does not re-check the sequence after the field reads"
        );
        assert!(
            handler.contains("if REQUEST_STATE.load(Ordering::Acquire) != state {"),
            "the handler does not re-verify the live-state gate"
        );
        let epoch_reads = handler.matches("REQUEST_ID.load").count()
            + handler.matches("REQUEST_STATE.load").count();
        assert!(
            epoch_reads >= 3,
            "F-TLB-2: fewer than 3 epoch reads remain in the handler window"
        );
    }

    // === F-TLB-3: a mid-loop send failure terminates the request.

    /// The topology send arm stores `Faulted` (and traces it) before
    /// propagating the error -- a request can no longer dangle
    /// Published and handler-acceptable.
    #[test]
    fn fix_tlb3_send_failure_faulted() {
        let tlb = read_anchor(TLB_RS);
        assert!(
            !tlb.contains("unsafe { send_tlb_shootdown_ipi(logical) }?;"),
            "F-TLB-3: the `?` abort survives on the send path"
        );
        assert!(
            tlb.contains("if let Err(err) = unsafe { send_tlb_shootdown_ipi(logical) }"),
            "the send arm does not catch the error to terminate first"
        );
        assert!(
            tlb.contains("REQUEST_STATE.store(ShootdownState::Faulted as u8, Ordering::Release);"),
            "the Faulted terminal store is missing"
        );
        let fault_pos = pos(&tlb, "ShootdownState::Faulted as u8");
        let send_pos = pos(&tlb, "for cpu in 0..MAX_ONLINE_TLB_CPUS {\n        let bit = 1u64 << cpu;\n        if cpu != initiator && target_mask & bit != 0 {");
        let ipis_pos = pos(&tlb, "REQUEST_STATE.store(ShootdownState::IpisSent as u8");
        assert!(
            send_pos < fault_pos && fault_pos < ipis_pos,
            "the Faulted store is not inside the send loop"
        );
    }

    // === F-TLB-4: every bound is the online width.

    /// The publish/sync/live-scan paths are bounded by
    /// `MAX_ONLINE_TLB_CPUS`; `MAX_TRACKED_CPUS` survives only as the
    /// (harmless, wider) array width.
    #[test]
    fn fix_tlb4_online_bound_unified() {
        let tlb = read_anchor(TLB_RS);
        let code = code_only(&tlb);
        assert!(
            !code.contains("cpu < MAX_TRACKED_CPUS") && !code.contains("cpu >= MAX_TRACKED_CPUS"),
            "F-TLB-4: a publish/sync guard still uses the tracked width"
        );
        let live = window_text(
            &tlb,
            "pub fn vspace_recorded_live(",
            "/// F-TLB-5: record a CPU loss",
        );
        assert!(
            !live.contains("0..MAX_TRACKED_CPUS"),
            "F-TLB-4: vspace_recorded_live still scans the dead slots"
        );
        assert!(
            live.contains("0..MAX_ONLINE_TLB_CPUS"),
            "vspace_recorded_live is not bounded by the online width"
        );
        assert!(
            tlb.matches("if cpu < MAX_ONLINE_TLB_CPUS {").count() >= 2
                && tlb.contains("if cpu >= MAX_ONLINE_TLB_CPUS {"),
            "the publish/sync guards are not at the online width"
        );
    }

    // === F-TLB-5: the timeout is a clock and the mask has a clear.

    /// The wait loop is TSC-deadline-bounded; every unacked target is
    /// quarantined by `mark_tlb_cpu_offline` (ONLINE bit cleared,
    /// eviction recorded).
    #[test]
    fn fix_tlb5_timeout_is_clocked_and_mask_has_clear() {
        let tlb = read_anchor(TLB_RS);
        assert!(
            tlb.contains("const TLB_ACK_DEADLINE_TSC: u64"),
            "the TSC deadline bound is missing"
        );
        let drive = window_text(&tlb, "fn drive_shootdown(", "/// IPI context:");
        assert!(
            drive.contains("read_ordered_tsc"),
            "the ack wait is not deadline-bounded"
        );
        assert!(
            !drive.contains("for _ in 0..TLB_ACK_SPIN_LIMIT {"),
            "F-TLB-5: the bare spin-count wait survives in drive_shootdown"
        );
        assert!(
            tlb.contains("let missing = target_mask & !acknowledged;")
                && tlb.contains("mark_tlb_cpu_offline(cpu);"),
            "the unacked-target quarantine loop is missing"
        );
        assert!(
            tlb.contains("pub fn mark_tlb_cpu_offline(cpu: usize) -> bool"),
            "mark_tlb_cpu_offline is missing"
        );
        let off = window_text(
            &tlb,
            "pub fn mark_tlb_cpu_offline(",
            "/// F-TLB-7: is a deferred stale-mark",
        );
        assert!(
            off.contains("QUARANTINED_TLB_CPUS.fetch_or(bit"),
            "the quarantine record is not written"
        );
        assert!(
            off.contains("ONLINE_TLB_CPUS.fetch_and(!bit"),
            "the ONLINE bit is never cleared -- the mask is still set-only"
        );
    }

    // === F-TLB-6: the host model is a production twin.

    /// `ipis_sent`/`waiting_for_acks` mirror the two real stores;
    /// `acknowledge` accepts Published|IpisSent|WaitingForAcks and
    /// ORs idempotently; `complete` carries the live-state gate;
    /// `fault` mirrors the send-failure store.
    #[test]
    fn fix_tlb6_model_is_production_twin() {
        let proto = read_anchor(PROTO_RS);
        assert!(
            proto.contains("pub fn waiting_for_acks(&mut self, id: u64)"),
            "the WaitingForAcks store is not a distinct model step"
        );
        assert!(
            proto.contains("pub fn fault(&mut self, id: u64)"),
            "the Faulted store is not modeled"
        );
        let ack = window_text(&proto, "pub fn acknowledge(", "pub fn complete(");
        assert!(
            ack.contains("ShootdownState::Published") && ack.contains("ShootdownState::IpisSent"),
            "F-TLB-6: model ack still limited to WaitingForAcks"
        );
        assert!(
            !ack.contains("DuplicateAck"),
            "F-TLB-6: a re-fired ack is still an error in the model"
        );
        let complete = window_text(
            &proto,
            "pub fn complete(",
            "/// Production mirror: the send-failure",
        );
        assert!(
            complete.contains("ShootdownState::Published")
                && complete.contains("ShootdownState::WaitingForAcks"),
            "F-TLB-6: complete() still lacks the live-state gate"
        );
        // The host tests were re-aimed to drive the production store
        // sequence and the idempotent duplicate.
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.matches("model.waiting_for_acks(").count() >= 3,
            "the model tests do not drive waiting_for_acks"
        );
    }

    // === F-TLB-7: the stale-mark sweep is deferred out of the hold.

    /// `arm_stale_sweep` replaces the inline 256-entry sweep at the
    /// call site; `drain_stale_sweeps` runs on both publish paths;
    /// the dispatch consults `stale_sweep_pending_for` next to
    /// `tlb_stale`.
    #[test]
    fn fix_tlb7_sweep_deferred_and_consulted() {
        let tlb = read_anchor(TLB_RS);
        assert!(
            !tlb.contains(
                "REQUEST_STATE.store(ShootdownState::Completed as u8, Ordering::Release);\n            r01d_trace(\"TLB_COMPLETE\", id, pml4, initiator, acknowledged);\n            mark_inactive_threads_stale(pml4);"
            ),
            "F-TLB-7: the inline sweep still runs at the call site"
        );
        assert!(
            tlb.contains("arm_stale_sweep(pml4);"),
            "the vspace arm does not record the deferred sweep"
        );
        assert!(
            tlb.contains("static PENDING_STALE_SWEEPS:")
                && tlb.contains("fn drain_stale_sweeps()")
                && tlb.contains("pub fn stale_sweep_pending_for(root: PhysAddr) -> bool"),
            "the deferred-sweep machinery is missing"
        );
        let pending = window_text(
            &tlb,
            "pub fn publish_pending_vspace(",
            "/// Update the active-CR3 record",
        );
        assert!(
            pending.contains("drain_stale_sweeps();"),
            "publish_pending_vspace does not drain armed sweeps"
        );
        let active = window_text(
            &tlb,
            "pub fn publish_active_vspace(",
            "/// Synchronize a CPU's record",
        );
        assert!(
            active.contains("drain_stale_sweeps();"),
            "publish_active_vspace does not drain armed sweeps"
        );
        // The sweep itself is unchanged -- it is now only invoked by
        // the drain, never at the flush call site.
        let sweep = window_text(&tlb, "fn mark_inactive_threads_stale(", "fn cpu_bit(");
        assert!(
            sweep.contains("entry.tcb.tlb_stale.store(true, Ordering::Release);"),
            "the mark write drifted"
        );
        let sched = read_anchor(SCHED_RS);
        assert!(
            sched.contains("crate::mm::tlb::stale_sweep_pending_for(entry.tcb.vspace_root)"),
            "the dispatch consult is missing"
        );
        assert!(
            sched.contains("entry.tcb.tlb_stale.swap(false, Ordering::Acquire)"),
            "the tlb_stale consume drifted off the switch path"
        );
    }

    /// s05-l6 (boot reliability): a duplicate arm while the same root is
    /// already pending must not publish a second ring slot (no extra
    /// `PENDING_STALE_COUNT.fetch_add` on the coalesce path).
    #[test]
    fn s05_l6_stale_sweep_coalesces_duplicate_pending_root() {
        let tlb = read_anchor(TLB_RS);
        let body = window_text(&tlb, "fn arm_stale_sweep", "fn drain_stale_sweeps");
        let coalesce = body
            .find("stale_sweep_pending_for(pml4)")
            .expect("pending-root coalesce consult");
        let early = body
            .find("return;")
            .expect("coalesce early return");
        let count_add = body
            .find("PENDING_STALE_COUNT.fetch_add")
            .expect("count publish");
        assert!(
            coalesce < early && early < count_add,
            "coalesce must return before the count publish"
        );
        assert!(
            !body.contains("mark_inactive_threads_stale("),
            "arm must not sweep THREADS under PAGE_TABLE_EDIT_LOCK"
        );
    }

    /// s05-l6 (boot reliability): when every ring slot is armed with distinct
    /// roots the newcomer is remembered in `PENDING_STALE_OVERFLOW` for the
    /// drain path, not swept or dropped from the arm site.
    #[test]
    fn s05_l6_stale_sweep_ring_full_applies_overflow() {
        let tlb = read_anchor(TLB_RS);
        let body = window_text(&tlb, "fn arm_stale_sweep", "fn drain_stale_sweeps");
        assert!(
            !body.contains("stale-sweep ring full"),
            "armed sweeps must not be dropped on a full ring"
        );
        assert!(
            !body.contains("mark_inactive_threads_stale("),
            "arm must not sweep THREADS under PAGE_TABLE_EDIT_LOCK"
        );
        assert!(
            body.contains("PENDING_STALE_OVERFLOW"),
            "full ring must record the root in the overflow slot"
        );
        let drain = window_text(&tlb, "fn drain_stale_sweeps", "/// Send a TLB shootdown");
        assert!(
            drain.contains("PENDING_STALE_OVERFLOW")
                && drain.contains("mark_inactive_threads_stale("),
            "drain must sweep overflow outside the PTE edit hold"
        );
    }

    /// s05-l6 (boot reliability): when overflow already holds a different
    /// armed root, the arm site records `PENDING_STALE_SATURATED` instead of
    /// undoing the count and dropping the shootdown.
    #[test]
    fn s05_l6_stale_sweep_overflow_collision_sets_saturated() {
        let tlb = read_anchor(TLB_RS);
        let body = window_text(&tlb, "fn arm_stale_sweep", "fn drain_stale_sweeps");
        assert!(
            body.contains("PENDING_STALE_SATURATED.store"),
            "distinct-root overflow collision must set the saturated flag"
        );
        assert!(
            !body.contains("PENDING_STALE_COUNT.fetch_sub(1, Ordering::AcqRel);\n}"),
            "arm must not drop a required shootdown with a lone count undo"
        );
        assert!(
            !body.contains("mark_inactive_threads_stale("),
            "arm must not sweep THREADS under PAGE_TABLE_EDIT_LOCK"
        );
        let drain = window_text(&tlb, "fn drain_stale_sweeps", "fn mark_all_threads_stale");
        assert!(
            drain.contains("PENDING_STALE_SATURATED") && drain.contains("mark_all_threads_stale("),
            "drain must conservative-sweep when saturated"
        );
        // Saturation loses the root's pending mark, so the per-root consult
        // cannot cover a Running thread: the sweep must mark it too.
        let sweep = window_text(
            &tlb,
            "fn mark_all_threads_stale",
            "fn pending_stale_armed_slots",
        );
        assert!(
            !sweep.contains("ThreadState::Running"),
            "saturation sweep must not skip Running threads"
        );
        assert!(
            sweep.contains("entry.tcb.tlb_stale.store(true, Ordering::Release);"),
            "saturation sweep must mark every TCB stale"
        );
        // A same-root repick writes no CR3, so it must consume the mark.
        let sched = read_anchor(SCHED_RS);
        let repick = window_text(&sched, "if old_idx == new_idx {", "let mut force_tlb_flush");
        assert!(
            repick.contains("tlb_stale.swap(false, Ordering::Acquire)")
                && repick.contains("flush_local_tlb_all()"),
            "same-root repick must consume tlb_stale and flush locally"
        );
    }

    // === F-TLB-8: the non-topology build uses dense claimed indices.

    /// `current_cpu_index` no longer returns the raw APIC id; a claim
    /// table maps sparse ids to dense slots at registration and the
    /// send loop resolves the real APIC id back.
    #[test]
    fn fix_tlb8_dense_index_nontopology() {
        let tlb = read_anchor(TLB_RS);
        assert!(
            !tlb.contains(
                "pub fn current_cpu_index() -> usize {\n    current_apic_id() as usize\n}"
            ),
            "F-TLB-8: the raw-APIC index survives"
        );
        assert!(
            tlb.contains("fn apic_to_tlb_index(apic_id: u32) -> Option<usize>")
                && tlb.contains("static APIC_TO_TLB_INDEX:")
                && tlb.contains("static TLB_INDEX_TO_APIC:")
                && tlb.contains("static NEXT_TLB_CPU_INDEX:"),
            "the APIC->index claim machinery is missing"
        );
        assert!(
            tlb.contains("apic_to_tlb_index(current_apic_id()).unwrap_or(usize::MAX)"),
            "current_cpu_index does not fail closed on an unregistered CPU"
        );
        let reg = window_text(
            &tlb,
            "pub fn register_online_cpu(apic_id: usize",
            "/// Announce the CR3 a CPU is about to install",
        );
        assert!(
            reg.contains("NEXT_TLB_CPU_INDEX.fetch_add(1, Ordering::AcqRel)"),
            "registration does not allocate the dense slot"
        );
        let code = code_only(&tlb);
        assert!(
            !code.contains("send_tlb_shootdown_ipi(cpu as u8)"),
            "the send loop still treats the dense index as an APIC id"
        );
        assert!(
            tlb.contains("send_tlb_shootdown_ipi(TLB_INDEX_TO_APIC[cpu].load(Ordering::Acquire))"),
            "the send loop does not resolve the real APIC id"
        );
        let modrs = read_anchor(MOD_RS);
        assert!(
            modrs.contains("tlb::register_online_cpu(tlb::current_apic_id() as usize"),
            "the BSP registration does not pass the raw APIC id"
        );
        let smp = read_anchor(SMP_RS);
        assert!(
            smp.contains("let cpu_id = crate::mm::tlb::current_apic_id() as usize;"),
            "the AP registration does not pass the raw APIC id"
        );
    }

    // === honest negatives: the correctness core is preserved.

    /// The strict-equality completion gate, the stale-ack guards, the
    /// publish wrappers, the unconditional CR3 write, and the destroy
    /// consult are all still exactly where the audit pinned them.
    #[test]
    fn fix_honest_negatives_preserved() {
        let tlb = read_anchor(TLB_RS);
        for needle in [
            "if acknowledged == target_mask && ACK_FOR_ID.load(Ordering::Acquire) == id {",
            "if REQUEST_ID.load(Ordering::Acquire) != id || target_mask & bit == 0 {",
            "fn vspace_recorded_live(root: PhysAddr) -> bool",
            "fn next_nonzero_id() -> u64",
            "pub fn flush_kernel_mappings_batched(",
            "pub fn handle_tlb_shootdown_ipi()",
        ] {
            assert!(tlb.contains(needle), "honest negative drifted: {needle}");
        }
        let sched = read_anchor(SCHED_RS);
        assert!(
            sched.contains("entry.tcb.tlb_stale.swap(false, Ordering::Acquire)"),
            "the tlb_stale consume drifted"
        );
        let code = code_only(&tlb);
        assert_eq!(
            code.matches("mark_inactive_threads_stale(PhysAddr::new(")
                .count(),
            1,
            "the sweep is invoked anywhere but the drain"
        );
    }

    // === defect-premise flips: the audit's defect needles now read
    //     healed state (expected-red upstream on the audit module).

    /// Every defect literal the audit module pinned is gone from the
    /// healed sources.
    #[test]
    fn fix_defect_needles_gone() {
        let tlb = read_anchor(TLB_RS);
        let code = code_only(&tlb);
        for needle in [
            "drop(_serial);\n            REQUEST_STATE.store(ShootdownState::Completed as u8, Ordering::Release);",
            "unsafe { send_tlb_shootdown_ipi(logical) }?;",
            "if cpu < MAX_TRACKED_CPUS {",
            "0..MAX_TRACKED_CPUS",
            "pub fn current_cpu_index() -> usize {\n    current_apic_id() as usize\n}",
            "REQUEST_STATE.store(ShootdownState::Completed as u8, Ordering::Release);\n            r01d_trace(\"TLB_COMPLETE\", id, pml4, initiator, acknowledged);\n            mark_inactive_threads_stale(pml4);",
        ] {
            assert!(!code.contains(needle), "defect needle survives: {needle}");
        }
        let proto = read_anchor(PROTO_RS);
        let pcode = code_only(&proto);
        assert!(
            !pcode.contains("Err(ProtocolError::DuplicateAck)"),
            "the model still rejects a re-fired ack"
        );
        let ack = window_text(&proto, "pub fn acknowledge(", "pub fn complete(");
        assert!(
            !ack.contains("self.state != ShootdownState::WaitingForAcks"),
            "the WaitingForAcks-only ack gate survives"
        );
    }

    // === scope + records.

    /// The lane's kernel/src diff is confined to the declared heal
    /// set; records files land inside the window too.
    #[test]
    fn fix_scope_confined() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD not frozen"
        );
        let kernel = diff_names(&["kernel/src/"]);
        let allowed = [
            "kernel/src/mm/tlb.rs",
            "kernel/src/mm/tlb_protocol.rs",
            "kernel/src/mm/mod.rs",
            "kernel/src/sched/scheduler.rs",
            "kernel/src/arch/x86_64/smp.rs",
        ];
        for f in &kernel {
            assert!(
                allowed.contains(&f.as_str()),
                "kernel/src file outside the declared heal set: {f}"
            );
        }
        let audit_delta = diff_names(&[AUDIT]);
        assert!(
            audit_delta.is_empty(),
            "AUDIT_FINDINGS.md touched (integrator-owned ledger)"
        );
    }

    /// The declared records exist at HEAD: the pin file, the FIX
    /// doc, the sidecar, and the .gitignore negations.
    #[test]
    fn fix_declared_files() {
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert!(
                repo_root().join(path).exists(),
                "declared lane artifact missing: {path}"
            );
        }
        let gitignore = read_anchor(".gitignore");
        assert!(
            gitignore.contains("!kernel/logs/fix-tlb-liveness/**/*.{log,txt}")
                || gitignore.contains("!kernel/logs/fix-tlb-liveness/**/*.log"),
            ".gitignore lacks the fix-tlb-liveness evidence negation"
        );
        assert!(
            gitignore.contains("!kernel/logs/solo-integration/fix-tlb-liveness.cmd.txt"),
            ".gitignore lacks the sidecar negation"
        );
    }

    /// Bookkeeping admits: sorted MODS + sorted ROWS seat +
    /// `pub mod` at lib.rs END + TRACK-U row + ASCII.
    #[test]
    fn fix_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_fix_w25_tlb_liveness;"),
            "MODS does not admit r_fix_w25_tlb_liveness"
        );
        assert!(
            successor_admits("| w25-fix-tlb-liveness |"),
            "ROWS does not admit the lane's ledger row"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_tlb_liveness;"),
            "the END decl is missing"
        );
        // The END decl rides after the audit lane's decl.
        assert!(
            pos(&lib, "pub mod r_audit_tlb_liveness;")
                < pos(&lib, "pub mod r_fix_w25_tlb_liveness;"),
            "the fix decl must follow the audit decl at END"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-fix-tlb-liveness |"),
            "TRACK-U row missing"
        );
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
    }
}
