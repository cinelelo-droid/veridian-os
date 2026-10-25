//! hark/fpu-ipi — cross-core lazy-FPU flush.
//!
//! `fpu_policy` is `#[path]`-mounted verbatim (lib.rs). The model below
//! has two cores (live register file + recorded owner each) and a slot
//! table (generation, `fpu_init`, saved buffer, `assigned_cpu`). The `#NM`
//! handler is driven through the production `nm_plan` /
//! `owner_save_allowed`; the placement-change protocol through the
//! production `flush_verdict` (what the flush-IPI handler / local
//! `ensure_fpu_saved` do on the source core) and `move_allowed` (the
//! re-check under the source queue lock); destroy / re-configure through
//! `retire_record`.
//!
//! * Discrimination tests reproduce the pre-fix behaviours: the
//!   `set_affinity` non-Ready branch (Suspended/Faulted/Inactive) rewrote
//!   `assigned_cpu` with no flush, and `migrate_thread_core` / the Ready
//!   affinity branch did not re-check after `ensure_fpu_saved` released
//!   the source queue lock (TOCTOU).
//! * An exhaustive ordering model enumerates every interleaving (up to a
//!   bound) of: the thread running and writing its registers, other
//!   threads trapping on either core, the two-phase move (flush ... commit
//!   with arbitrary events in between), re-configure and delete — and
//!   checks that the thread always resumes on its newest state, no core
//!   ever claims it except its assigned core, and no core claims a
//!   destroyed or re-configured image.
//! * Source pins tie the model to the wiring in files the host crate
//!   cannot mount (scheduler.rs, fpu_flush.rs, idt.rs, smp.rs).

use crate::fpu_policy::*;

const CORES: usize = 2;
const T: usize = 5; // thread under test
const U: usize = 6; // other thread, lives on core 0
const V: usize = 7; // other thread, lives on core 1
const INIT: u32 = 0; // model init image

#[derive(Clone, Debug)]
struct Tcb {
    generation: u64,
    fpu_init: bool,
    saved: u32,
    assigned: usize,
}

#[derive(Clone, Debug)]
struct World {
    live: [u32; CORES],
    owner: [Option<FpuOwner>; CORES],
    slots: Vec<Option<Tcb>>,
    /// Value T last wrote (what it must see when it next runs).
    expect_t: u32,
    next_val: u32,
    next_gen: u64,
    /// A flush done, commit not yet attempted (phase 1 of a move).
    move_pending: bool,
}

impl World {
    fn new() -> Self {
        let mut slots = vec![None; 8];
        slots[T] = Some(Tcb { generation: 1, fpu_init: false, saved: 0, assigned: 0 });
        slots[U] = Some(Tcb { generation: 2, fpu_init: false, saved: 0, assigned: 0 });
        slots[V] = Some(Tcb { generation: 3, fpu_init: false, saved: 0, assigned: 1 });
        World {
            live: [0xDEAD; CORES],
            owner: [None; CORES],
            slots,
            expect_t: INIT,
            next_val: 100,
            next_gen: 10,
            move_pending: false,
        }
    }

    fn me(&self, idx: usize) -> FpuOwner {
        FpuOwner { idx, generation: self.slots[idx].as_ref().unwrap().generation }
    }

    /// `device_not_available_handler` on `core` for `idx`.
    fn nm(&mut self, core: usize, idx: usize) {
        let t = self.slots[idx].as_ref().unwrap();
        let cur = FpuOwner { idx, generation: t.generation };
        let plan = nm_plan(self.owner[core], cur, t.fpu_init);
        if let Some(o) = plan.save_last {
            if let Some(s) = self.slots[o.idx].as_mut() {
                if owner_save_allowed(o, Some(s.generation)) {
                    s.saved = self.live[core];
                }
            }
        }
        match plan.load {
            FpuLoad::Keep => {}
            FpuLoad::Restore | FpuLoad::Reset => {
                let s = self.slots[idx].as_mut().unwrap();
                if plan.load == FpuLoad::Reset {
                    s.saved = INIT;
                    s.fpu_init = true;
                }
                self.live[core] = s.saved;
                self.owner[core] = Some(cur);
            }
        }
    }

    /// Thread `idx` is dispatched on its assigned core, uses SIMD (trap),
    /// reads its registers, writes a fresh value, and is switched out
    /// (lazy: nothing saved). Returns what it read.
    fn run(&mut self, idx: usize) -> u32 {
        let core = self.slots[idx].as_ref().unwrap().assigned;
        self.nm(core, idx);
        let seen = self.live[core];
        self.next_val += 1;
        self.live[core] = self.next_val;
        if idx == T {
            self.expect_t = self.next_val;
        }
        seen
    }

    /// Flush slot `idx` from `core` (flush IPI handler / local
    /// `ensure_fpu_saved`): production `flush_verdict`. `idx` is never
    /// executing in this model when a flush runs (moves only target
    /// non-running threads).
    fn flush(&mut self, core: usize, idx: usize) -> bool {
        let slot_gen = self.slots[idx].as_ref().map(|t| t.generation);
        match flush_verdict(self.owner[core], idx, slot_gen, false) {
            FlushAction::SaveAndDrop => {
                self.slots[idx].as_mut().unwrap().saved = self.live[core];
                self.owner[core] = None;
                true
            }
            FlushAction::DropStale => {
                self.owner[core] = None;
                true
            }
            FlushAction::Done => true,
            FlushAction::Busy => false,
        }
    }

    /// Commit of a placement change of T to the other core, under the
    /// source queue lock. `recheck` = the fix (`move_allowed`).
    fn commit_move(&mut self, recheck: bool) -> bool {
        let t = self.slots[T].as_ref().unwrap();
        let src = t.assigned;
        if recheck && !move_allowed(self.owner[src], T, t.generation) {
            return false;
        }
        self.slots[T].as_mut().unwrap().assigned = 1 - src;
        true
    }

    /// `configure_user_thread`: new image, same slot + generation.
    fn configure(&mut self, retire: bool) {
        let src = self.slots[T].as_ref().unwrap().assigned;
        self.slots[T].as_mut().unwrap().fpu_init = false;
        self.expect_t = INIT;
        if retire {
            self.owner[src] = retire_record(self.owner[src], T);
        }
    }

    /// `delete_thread` + slot recycled by a new thread (new generation).
    fn delete_and_recycle(&mut self, retire: bool) {
        let src = self.slots[T].as_ref().unwrap().assigned;
        if retire {
            self.owner[src] = retire_record(self.owner[src], T);
        }
        self.next_gen += 1;
        self.slots[T] = Some(Tcb { generation: self.next_gen, fpu_init: false, saved: 0, assigned: src });
        self.expect_t = INIT;
    }

    /// No core other than T's assigned one may claim T's live generation.
    fn claims_ok(&self) -> bool {
        let t = self.slots[T].as_ref().unwrap();
        let me = FpuOwner { idx: T, generation: t.generation };
        (0..CORES).all(|c| c == t.assigned || self.owner[c] != Some(me))
    }
}

// ── discrimination: the pre-fix paths lose state ────────────────────────

/// T runs on core 0 (state live there), is suspended, its affinity is
/// moved to core 1, it is resumed and runs on core 1.
fn suspended_affinity_move(flush_first: bool) -> (u32, u32, u32) {
    let mut w = World::new();
    w.run(T);
    let newest = w.expect_t;
    // SYS_SET_AFFINITY on a Suspended thread (non-Ready branch).
    if flush_first {
        assert!(w.flush(0, T));
        assert!(w.commit_move(true));
    } else {
        w.slots[T].as_mut().unwrap().assigned = 1; // legacy: rewrite only
    }
    let seen_on_b = w.run(T); // resumed on core 1
    let written_on_b = w.expect_t;
    w.run(V); // core 1: V traps -> T saved there
    w.run(U); // core 0: U traps -> (legacy) stale claim saves old regs over T
    (newest, seen_on_b, w.slots[T].as_ref().unwrap().saved ^ written_on_b)
}

#[test]
fn legacy_affinity_move_of_suspended_thread_resumes_stale_and_is_overwritten() {
    let (newest, seen, diff) = suspended_affinity_move(false);
    assert_ne!(seen, newest, "legacy path must reproduce the stale resume");
    assert_ne!(diff, 0, "legacy path: core 0's stale claim overwrote the newer saved state");
}

#[test]
fn fixed_affinity_move_of_suspended_thread_keeps_state() {
    let (newest, seen, diff) = suspended_affinity_move(true);
    assert_eq!(seen, newest);
    assert_eq!(diff, 0);
}

/// Flush, then T is dispatched on the source and re-acquires the FPU
/// before the commit (the window between `ensure_fpu_saved` dropping the
/// source queue lock and the migration code re-taking it).
fn toctou_move(recheck: bool) -> Option<(u32, u32)> {
    let mut w = World::new();
    w.run(T);
    assert!(w.flush(0, T));
    w.run(T); // window: T runs on core 0 again and owns its registers
    let newest = w.expect_t;
    if !w.commit_move(recheck) {
        return None;
    }
    let seen = w.run(T);
    Some((newest, seen))
}

#[test]
fn legacy_move_without_recheck_loses_state() {
    let (newest, seen) = toctou_move(false).unwrap();
    assert_ne!(newest, seen);
}

#[test]
fn recheck_refuses_move_after_fpu_reacquired() {
    assert_eq!(toctou_move(true), None);
}

// ── exhaustive ordering model ───────────────────────────────────────────

#[derive(Copy, Clone, Debug)]
enum Ev {
    RunT,
    RunU,
    RunV,
    /// Phase 1 of a move of T: flush on its assigned core.
    Flush,
    /// Phase 2: commit under the source lock (requires a prior Flush).
    Commit,
    Configure,
    Delete,
}

const ALPHABET: [Ev; 7] =
    [Ev::RunT, Ev::RunU, Ev::RunV, Ev::Flush, Ev::Commit, Ev::Configure, Ev::Delete];

#[derive(Copy, Clone)]
struct Protocol {
    flush: bool,
    recheck: bool,
    retire: bool,
}

const FIXED: Protocol = Protocol { flush: true, recheck: true, retire: true };

/// Run `seq`; return the first violated property, if any.
fn check(seq: &[Ev], p: Protocol) -> Result<(), String> {
    let mut w = World::new();
    for (i, ev) in seq.iter().enumerate() {
        match ev {
            Ev::RunT => {
                let expect = w.expect_t;
                let seen = w.run(T);
                if seen != expect {
                    return Err(format!("step {i}: T resumed on {seen}, newest was {expect}"));
                }
            }
            Ev::RunU => {
                w.run(U);
            }
            Ev::RunV => {
                w.run(V);
            }
            Ev::Flush => {
                if p.flush {
                    let src = w.slots[T].as_ref().unwrap().assigned;
                    w.flush(src, T);
                }
                w.move_pending = true;
            }
            Ev::Commit => {
                if !w.move_pending {
                    continue;
                }
                w.move_pending = false;
                w.commit_move(p.recheck);
            }
            Ev::Configure => w.configure(p.retire),
            Ev::Delete => w.delete_and_recycle(p.retire),
        }
        if !w.claims_ok() {
            return Err(format!("step {i}: a non-assigned core claims T"));
        }
        if p.retire && matches!(ev, Ev::Configure | Ev::Delete) {
            let src = w.slots[T].as_ref().unwrap().assigned;
            if w.owner[src].map(|o| o.idx) == Some(T) {
                return Err(format!("step {i}: retired image still claimed"));
            }
        }
    }
    Ok(())
}

fn for_all_sequences(len: usize, f: &mut dyn FnMut(&[Ev])) {
    let mut seq = vec![Ev::RunT; len];
    let n = ALPHABET.len();
    let total = n.pow(len as u32);
    for code in 0..total {
        let mut c = code;
        for slot in seq.iter_mut() {
            *slot = ALPHABET[c % n];
            c /= n;
        }
        f(&seq);
    }
}

#[test]
fn ordering_model_fixed_protocol_never_loses_or_leaks_state() {
    let mut checked = 0usize;
    for len in 1..=7 {
        for_all_sequences(len, &mut |seq| {
            if let Err(e) = check(seq, FIXED) {
                panic!("{seq:?}: {e}");
            }
            checked += 1;
        });
    }
    assert!(checked > 900_000, "model too small: {checked}");
}

#[test]
fn ordering_model_discriminates_each_part_of_the_fix() {
    // Each part removed on its own must produce a counterexample.
    // (Flush without recheck = the pre-fix migrate/Ready-affinity paths;
    // neither = the pre-fix non-Ready affinity branch. A recheck alone is
    // safe but refuses every move while T owns its core's registers.)
    let variants = [
        ("legacy non-Ready affinity", Protocol { flush: false, recheck: false, ..FIXED }),
        ("no recheck", Protocol { recheck: false, ..FIXED }),
    ];
    for (name, p) in variants {
        let mut found = None;
        for len in 1..=6 {
            for_all_sequences(len, &mut |seq| {
                if found.is_none() && check(seq, p).is_err() {
                    found = Some(seq.to_vec());
                }
            });
            if found.is_some() {
                break;
            }
        }
        assert!(found.is_some(), "{name}: model found no counterexample");
    }
    // Without retire, the re-configured image's claim survives.
    let mut w = World::new();
    w.run(T);
    w.configure(false);
    assert_eq!(w.owner[0], Some(w.me(T)), "legacy configure keeps the claim");
    let mut w = World::new();
    w.run(T);
    w.configure(true);
    assert_eq!(w.owner[0], None);
}

#[test]
fn fixed_protocol_still_moves_threads() {
    // Liveness: flush + recheck do move a thread that owns its registers.
    let mut w = World::new();
    let first = w.run(T);
    assert_eq!(first, INIT);
    let newest = w.expect_t;
    assert!(w.flush(0, T));
    assert!(w.commit_move(true));
    assert_eq!(w.slots[T].as_ref().unwrap().assigned, 1);
    assert_eq!(w.run(T), newest);
    assert!(w.claims_ok());
}

// ── flush verdict properties (torn / stale requests are harmless) ───────

#[test]
fn flush_verdict_never_drops_a_live_owner_unsaved() {
    for rec_idx in 0..4usize {
        for rec_gen in 0..3u64 {
            for idx in 0..4usize {
                for slot_gen in [None, Some(0u64), Some(1), Some(2)] {
                    for executing in [false, true] {
                        let rec = Some(FpuOwner { idx: rec_idx, generation: rec_gen });
                        let a = flush_verdict(rec, idx, slot_gen, executing);
                        let live_owner = rec_idx == idx && slot_gen == Some(rec_gen);
                        match a {
                            FlushAction::DropStale => assert!(!live_owner),
                            FlushAction::Done => assert_ne!(rec_idx, idx),
                            FlushAction::SaveAndDrop => assert!(live_owner && !executing),
                            FlushAction::Busy => assert!(live_owner && executing),
                        }
                    }
                }
            }
        }
    }
    assert_eq!(flush_verdict(None, 3, Some(1), false), FlushAction::Done);
}

#[test]
fn move_allowed_and_retire_record() {
    let me = FpuOwner { idx: 5, generation: 9 };
    assert!(!move_allowed(Some(me), 5, 9));
    assert!(move_allowed(Some(FpuOwner { idx: 5, generation: 8 }), 5, 9)); // dead owner
    assert!(move_allowed(Some(FpuOwner { idx: 6, generation: 9 }), 5, 9));
    assert!(move_allowed(None, 5, 9));
    assert_eq!(retire_record(Some(me), 5), None);
    assert_eq!(retire_record(Some(FpuOwner { idx: 5, generation: 1 }), 5), None);
    assert_eq!(retire_record(Some(me), 4), Some(me));
}

#[test]
fn flush_protocol_words() {
    for seq in [1u64, 2, 0xFFFF, 1 << 40] {
        for idx in [0usize, 5, 255, 0xFFFF] {
            assert_eq!(flush_request_decode(flush_request_word(seq, idx)), (seq, idx));
        }
        for res in [FLUSH_RES_DONE, FLUSH_RES_BUSY] {
            let ack = flush_ack_word(seq, res);
            assert_eq!(flush_ack_for(ack, seq), Some(res));
            // A late ack for an abandoned request never answers a newer one.
            assert_eq!(flush_ack_for(ack, seq + 1), None);
        }
    }
    // Initial (zero) ack word never answers anything.
    assert_eq!(flush_ack_for(0, 0), None);
    assert_eq!(flush_ack_for(0, 1), None);
    assert_eq!(flush_result(FlushAction::Busy), FLUSH_RES_BUSY);
    assert_eq!(flush_result(FlushAction::SaveAndDrop), FLUSH_RES_DONE);
    assert_eq!(flush_result(FlushAction::DropStale), FLUSH_RES_DONE);
}

// ── source pins ─────────────────────────────────────────────────────────

fn src(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../src/{}", env!("CARGO_MANIFEST_DIR"), rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

fn fn_body<'a>(s: &'a str, sig: &str) -> &'a str {
    let start = s.find(sig).unwrap_or_else(|| panic!("missing {sig}"));
    let rest = &s[start..];
    // Top-level fns close with a column-0 `}`.
    let end = rest.find("\n}\n").map(|e| e + 3).unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn pin_ensure_fpu_saved_remote_leg_uses_flush_ipi() {
    let s = src("sched/scheduler.rs");
    let body = fn_body(&s, "pub fn ensure_fpu_saved(");
    assert!(body.contains("crate::sched::fpu_flush::flush_remote(cpu_id, thread_idx)"));
    assert!(body.contains("cpu_id == crate::mm::tlb::current_cpu_index()"));
    // The local in-queue path still refuses a non-local XSAVE (only the
    // timer path calls it, always for its own core).
    assert!(s.contains("if queue_cpu != crate::mm::tlb::current_cpu_index() {\n                return false;"));
}

#[test]
fn pin_every_placement_change_flushes_and_rechecks() {
    let s = src("sched/scheduler.rs");
    let mig = fn_body(&s, "pub fn migrate_thread_core(");
    let e = mig.find("ensure_fpu_saved(thread_idx, source_cpu)").expect("migrate: flush");
    let m = mig.find("move_allowed(source_queue.fpu_record(), thread_idx, generation)").expect("migrate: recheck");
    let b = mig.find("begin_remote_migration(thread_idx, source_cpu, target_cpu)").unwrap();
    assert!(e < m && m < b);

    let aff = fn_body(&s, "pub fn set_affinity(");
    // Ready branch: flush, lock, recheck, then migrate.
    let e1 = aff.find("ensure_fpu_saved(thread_idx, current_cpu)").unwrap();
    let r1 = aff.find("move_allowed(q_current.fpu_record(), thread_idx, entry.tcb.generation)").unwrap();
    let b1 = aff.find("begin_remote_migration(thread_idx, current_cpu, valid_cpu)").unwrap();
    assert!(e1 < r1 && r1 < b1);
    // Non-Ready branch (Suspended/Faulted/Inactive): flush + recheck
    // strictly before the `assigned_cpu` rewrite.
    let w = aff.find("entry.tcb.assigned_cpu = valid_cpu as u8;").unwrap();
    let e2 = aff[..w].rfind("ensure_fpu_saved(thread_idx, current_cpu)").unwrap();
    let r2 = aff[..w].rfind("move_allowed(q_current.fpu_record()").unwrap();
    assert!(e2 > b1 && e2 < r2 && r2 < w);
    assert!(aff[e2..w].contains("let q_current = CORE_QUEUES[current_cpu].lock();"));

    // Work stealing removes the victim from the ready list BEFORE the
    // (local) flush, so it cannot run again on the source.
    let pull = fn_body(&s, "pub fn handle_pull_task_ipi(");
    let rm = pull.find("remove_from_ready_queues_inner(&mut q, idx);").unwrap();
    let fl = pull.find("ensure_fpu_saved(idx, my_cpu)").unwrap();
    assert!(rm < fl);
}

#[test]
fn pin_assigned_cpu_writers_are_the_audited_set() {
    // Any new `assigned_cpu =` write is a new placement change that must
    // get the flush + recheck treatment; update this list deliberately.
    let s = src("sched/scheduler.rs");
    let writes = s.matches("tcb.assigned_cpu = ").count();
    // drain_push_mailbox (post-flush delivery), idle init, 2x spawn of a
    // fresh TCB, 2x reschedule-path (local flush under the held queue /
    // rollback to source), set_affinity non-Ready branch.
    assert_eq!(writes, 7, "assigned_cpu writers changed: audit FPU flush");
}

#[test]
fn pin_destroy_and_reconfigure_retire_the_claim() {
    let s = src("sched/scheduler.rs");
    let del = fn_body(&s, "pub fn delete_thread(");
    let r = del.find("retire_record(q.fpu_record(), thread_idx)").expect("delete retires");
    let free = del.find("*thread = None;").unwrap();
    assert!(r < free);
    let cfg = fn_body(&s, "pub fn configure_user_thread(");
    let q = cfg.find("let q = CORE_QUEUES[cpu].lock();").expect("configure holds the queue");
    let r = cfg.find("retire_record(q.fpu_record(), thread_idx)").expect("configure retires");
    let init = cfg.find("entry_slot.tcb.fpu_init = false;").unwrap();
    assert!(q < init && init < r);
}

#[test]
fn pin_flush_ipi_wiring() {
    let f = src("sched/fpu_flush.rs");
    assert!(f.contains("pub const FPU_FLUSH_VECTOR: u8 = 254;"));
    // Handler: bounded try_lock only, global order CORE_QUEUES -> THREADS.
    let h = &f[f.find("fn serve_flush(").unwrap()..];
    assert!(!h.contains(".lock()"), "IRQ handler must not spin unboundedly");
    let q = h.find("CORE_QUEUES[cpu].try_lock()").unwrap();
    let t = h.find("THREADS[idx].try_lock()").unwrap();
    assert!(q < t);
    assert!(h.contains("flush_verdict(record, idx, slot_generation, executing)"));
    let save = h.find("fpu_save_on(cpu, &mut entry.tcb.fpu_state)").unwrap();
    assert!(h[..save].contains("clear_ts()") && h[save..].contains("set_ts()"));
    // Requester: bounded wait, ack matched by seq.
    let r = &f[f.find("pub fn flush_remote(").unwrap()..f.find("pub fn handle_fpu_flush_ipi(").unwrap()];
    assert!(r.contains("for _ in 0..FLUSH_ROUNDS"));
    assert!(r.contains("flush_ack_for(FLUSH_ACK[target].load(Ordering::Acquire), seq)"));

    let idt = src("arch/x86_64/idt.rs");
    assert!(idt.contains("254 => {"));
    assert!(idt.contains("crate::sched::fpu_flush::handle_fpu_flush_ipi();"));
    assert!(idt.contains("isr_no_error!(isr_254, 254);"));
    assert!(idt.contains("set(254, isr_254, 0);"));
    let smp = src("arch/x86_64/smp.rs");
    assert!(smp.contains("pub unsafe fn send_fpu_flush_ipi("));
    assert!(smp.contains("crate::sched::fpu_flush::FPU_FLUSH_VECTOR"));
    // Above PULL_TASK (252), not the TLB vector (253) nor spurious (255).
    let tlb = src("mm/tlb.rs");
    assert!(tlb.contains("const TLB_IPI_VECTOR: u32 = 253;"));
}
