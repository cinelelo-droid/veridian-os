//! Lane 8 Wave-31 (fresh verification of base 1b2cc7566):
//! adversarial pins for five items. (1) Dedupe mirror: candidate
//! collection and Phase-3 report counting over alias grids,
//! cross-type same-id rows, object_ref 0 rows, the root-cnode
//! Phase-4 row, and the 257-distinct overflow boundary; mapped
//! verdict and distinct-set reports unchanged versus the pre-dedupe
//! mirror. (2) Mask fix: source-order precedence in
//! migrate_thread_core_identity (assigned-equal early Ok, then
//! mask refusal, then migrating-or-dying refusal) with a 32-cell
//! multiple-failure mirror, plus the complete_switch_out_record
//! fallback census. (3) Seam census recount: four shell syscall
//! doors in the main.rs shell section, the boot_vfs_server
//! retained-server site, and SeamBlocked sites. (4) First-boot
//! harness ok-site recount deriving executions. (5) BYE spot
//! recount: Bye arm erasure set against the ByeAck confirm, with
//! mirrored counter literals 2 (dirty origin) and 1 (clean).
//! Test-only: no production code changed. QEMU absent: TESTED only.

use crate::source_pins;

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist after offset {from}"))
        + from
}

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = find_after(src, start, end_anchor);
    &src[start..end]
}

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist"))
}

// ---------------------------------------------------------------------
// (1) Dedupe mirror. Type tags: 0 untyped, 1 endpoint,
// 2 notification, 3 frame, 4 cnode. Extents are present for every
// untyped or frame id except 99, each extent is 4096 bytes. The
// Phase-3 mirror follows space.rs: the untyped loop and the frame
// arm are extent-gated (copy extent, clear slot, count, phys),
// the endpoint, notification and non-root cnode arms count per
// candidate visit, a root cnode candidate is skipped in the loop
// and counted once by Phase 4, tcbs always report 0.
// ---------------------------------------------------------------------

type Cand = (u8, u64);
const ROOT_CNODE: u64 = 900;
const DESTROY_CAP: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Report {
    cnodes: usize,
    untypeds: usize,
    endpoints: usize,
    notifications: usize,
    tcbs: usize,
    frames: usize,
    phys: u64,
}

fn collect_mirror(slots: &[Cand], dedupe: bool) -> Result<Vec<Cand>, ()> {
    let mut out: Vec<Cand> = Vec::new();
    for &(t, id) in slots {
        if id == 0 {
            continue;
        }
        if dedupe && out.contains(&(t, id)) {
            continue;
        }
        if out.len() >= DESTROY_CAP {
            return Err(());
        }
        out.push((t, id));
    }
    Ok(out)
}

fn phase3_mirror(cands: &[Cand]) -> Report {
    let mut ut_present: Vec<u64> = Vec::new();
    let mut fr_present: Vec<u64> = Vec::new();
    for &(t, id) in cands {
        if t == 0 && id != 99 && !ut_present.contains(&id) {
            ut_present.push(id);
        }
        if t == 3 && id != 99 && !fr_present.contains(&id) {
            fr_present.push(id);
        }
    }
    let mut r = Report::default();
    for &(t, id) in cands {
        if t != 0 {
            continue;
        }
        if let Some(at) = ut_present.iter().position(|&x| x == id) {
            ut_present.remove(at);
            r.untypeds += 1;
            r.phys += 4096;
        }
    }
    for &(t, id) in cands {
        match t {
            1 => r.endpoints += 1,
            2 => r.notifications += 1,
            4 => {
                if id != ROOT_CNODE {
                    r.cnodes += 1;
                }
            }
            3 => {
                if let Some(at) = fr_present.iter().position(|&x| x == id) {
                    fr_present.remove(at);
                    r.frames += 1;
                    r.phys += 4096;
                }
            }
            _ => {}
        }
    }
    if cands.contains(&(4, ROOT_CNODE)) {
        r.cnodes += 1;
    }
    r
}

fn expected_distinct_report(slots: &[Cand]) -> Report {
    let mut distinct: Vec<Cand> = Vec::new();
    for &c in slots {
        if c.1 != 0 && !distinct.contains(&c) {
            distinct.push(c);
        }
    }
    let mut r = Report::default();
    for &(t, id) in &distinct {
        match t {
            0 => {
                if id != 99 {
                    r.untypeds += 1;
                    r.phys += 4096;
                }
            }
            1 => r.endpoints += 1,
            2 => r.notifications += 1,
            3 => {
                if id != 99 {
                    r.frames += 1;
                    r.phys += 4096;
                }
            }
            4 => r.cnodes += 1,
            _ => {}
        }
    }
    r
}

fn mapped_verdict(cands: &[Cand]) -> bool {
    cands.iter().any(|&(t, id)| t == 3 && id == 50)
}

#[test]
fn lane8_wave31_dedupe_mirror_pin() {
    // Named alias grid: endpoint 10 x3 slots, notification 20 x2,
    // cnode 40 x2, frame 50 x2, untyped 30 x2, endpoint 11 x1.
    let slots: Vec<Cand> = vec![
        (2, 20), (1, 10), (0, 30), (1, 10), (3, 50), (2, 20),
        (4, 40), (1, 11), (0, 30), (3, 50), (1, 10), (4, 40),
    ];
    let old_c = collect_mirror(&slots, false).expect("old collect fits");
    let new_c = collect_mirror(&slots, true).expect("new collect fits");
    assert_eq!(
        new_c,
        vec![(2, 20), (1, 10), (0, 30), (3, 50), (4, 40), (1, 11)],
        "dedupe collection is order-preserving, first occurrence wins"
    );
    assert_eq!(
        phase3_mirror(&old_c),
        Report { cnodes: 2, untypeds: 1, endpoints: 4, notifications: 2, tcbs: 0, frames: 1, phys: 8192 },
        "pre-dedupe report inflates endpoints, notifications, cnodes per alias"
    );
    assert_eq!(
        phase3_mirror(&new_c),
        Report { cnodes: 1, untypeds: 1, endpoints: 2, notifications: 1, tcbs: 0, frames: 1, phys: 8192 },
        "post-dedupe report counts each distinct object once, phys exact"
    );
    assert_eq!(phase3_mirror(&new_c), expected_distinct_report(&slots), "alias grid equals distinct expectation");
    assert!(mapped_verdict(&old_c) && mapped_verdict(&new_c), "mapped verdict refuses both ways on the alias grid");

    // Cross-type same id: id 7 under all five types stays distinct.
    let cross: Vec<Cand> = vec![(1, 7), (2, 7), (0, 7), (3, 7), (4, 7), (1, 7)];
    let cross_new = collect_mirror(&cross, true).expect("cross collect fits");
    assert_eq!(cross_new.len(), 5, "cross-type same-id pairs are not collapsed");
    assert_eq!(
        phase3_mirror(&cross_new),
        Report { cnodes: 1, untypeds: 1, endpoints: 1, notifications: 1, tcbs: 0, frames: 1, phys: 8192 },
        "cross-type same-id report counts per type"
    );
    let cross_old = collect_mirror(&cross, false).expect("cross old fits");
    assert_eq!(phase3_mirror(&cross_old).endpoints, 2, "pre-dedupe cross row inflates only the duplicated endpoint");

    // Object_ref 0: excluded under every type, never collected,
    // never consuming capacity, in both mirrors.
    let zeros: Vec<Cand> = vec![(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (1, 10), (1, 0), (2, 0)];
    assert_eq!(collect_mirror(&zeros, true).expect("zero collect fits"), vec![(1, 10)], "id 0 excluded under every type (new)");
    assert_eq!(collect_mirror(&zeros, false).expect("zero old fits"), vec![(1, 10)], "id 0 excluded under every type (old)");
    let many_zero: Vec<Cand> = (0..300).map(|i| ((i % 5) as u8, 0u64)).collect();
    assert!(collect_mirror(&many_zero, true).expect("300 zero slots fit").is_empty(), "300 zero-id slots collect to nothing, no overflow");
    assert!(collect_mirror(&many_zero, false).expect("300 zero slots fit old").is_empty(), "300 zero-id slots collect to nothing pre-dedupe too");

    // Missing extent id 99: counted by neither mirror.
    let missing: Vec<Cand> = vec![(0, 99), (0, 99), (3, 99), (3, 99)];
    assert_eq!(phase3_mirror(&collect_mirror(&missing, true).expect("missing fits")), Report::default(), "missing-extent row reports zero (new)");
    assert_eq!(phase3_mirror(&collect_mirror(&missing, false).expect("missing old fits")), Report::default(), "missing-extent row reports zero (old)");

    // Root cnode row: loop skips root, Phase 4 counts it once.
    let root_row: Vec<Cand> = vec![(4, ROOT_CNODE), (4, 40), (4, ROOT_CNODE), (4, 40)];
    assert_eq!(phase3_mirror(&collect_mirror(&root_row, true).expect("root fits")).cnodes, 2, "root row post-dedupe: non-root once plus Phase-4 root once");
    assert_eq!(phase3_mirror(&collect_mirror(&root_row, false).expect("root old fits")).cnodes, 3, "root row pre-dedupe: non-root per alias plus Phase-4 root");

    // Distinct set: old and new reports and mapped verdicts agree.
    let distinct_set: Vec<Cand> = vec![(1, 10), (2, 20), (0, 30), (3, 60), (4, 40)];
    let d_old = collect_mirror(&distinct_set, false).expect("distinct fits");
    let d_new = collect_mirror(&distinct_set, true).expect("distinct new fits");
    assert_eq!(d_old, d_new, "distinct set collects identically");
    assert_eq!(phase3_mirror(&d_old), phase3_mirror(&d_new), "distinct set reports identically");
    assert_eq!(mapped_verdict(&d_old), mapped_verdict(&d_new), "distinct set mapped verdict identical");
    assert!(!mapped_verdict(&d_new), "frame 60 is not the mapped frame 50");

    // Overflow boundary at 256 distinct pairs.
    let distinct256: Vec<Cand> = (0..256u64).map(|i| (1u8, 1000 + i)).collect();
    assert_eq!(collect_mirror(&distinct256, true).expect("256 distinct fit").len(), 256, "256 distinct pairs fit exactly (new)");
    assert_eq!(collect_mirror(&distinct256, false).expect("256 distinct fit old").len(), 256, "256 distinct pairs fit exactly (old)");
    let distinct257: Vec<Cand> = (0..257u64).map(|i| (1u8, 1000 + i)).collect();
    assert!(collect_mirror(&distinct257, true).is_err(), "257th distinct pair overflows (new)");
    assert!(collect_mirror(&distinct257, false).is_err(), "257th distinct pair overflows (old)");
    let alias257: Vec<Cand> = vec![(1, 10); 257];
    assert_eq!(collect_mirror(&alias257, true).expect("alias row fits").len(), 1, "257 slots naming one object collect to one candidate (new)");
    assert!(collect_mirror(&alias257, false).is_err(), "257 slots naming one object overflow pre-dedupe");
    let mut cap_plus_alias = distinct256.clone();
    for _ in 0..100 {
        cap_plus_alias.push((1, 1000));
    }
    assert_eq!(collect_mirror(&cap_plus_alias, true).expect("cap plus aliases fit").len(), 256, "aliases past the cap do not consume capacity (new)");
    let mut cap_plus_zero = distinct256.clone();
    for _ in 0..50 {
        cap_plus_zero.push((3, 0));
    }
    assert_eq!(collect_mirror(&cap_plus_zero, true).expect("cap plus zeros fit").len(), 256, "zero-id slots past the cap do not consume capacity (new)");

    // Generated grid: 500 fixed-seed scenarios, up to 40 slots over
    // types 0..4 and ids {0, 7, 10, 20, 30, 50, 99}.
    let pool: [u64; 7] = [0, 7, 10, 20, 30, 50, 99];
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = move || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as u32
    };
    let (mut scenarios, mut with_dup, mut with_zero, mut with_mapped) = (0u32, 0u32, 0u32, 0u32);
    for _ in 0..500 {
        let n = (next() % 41) as usize;
        let mut slots: Vec<Cand> = Vec::new();
        for _ in 0..n {
            let t = (next() % 5) as u8;
            let id = pool[(next() % 7) as usize];
            slots.push((t, id));
        }
        scenarios += 1;
        let new_c = collect_mirror(&slots, true).expect("grid collect fits new");
        let old_c = collect_mirror(&slots, false).expect("grid collect fits old");
        let new_r = phase3_mirror(&new_c);
        let old_r = phase3_mirror(&old_c);
        assert_eq!(new_r, expected_distinct_report(&slots), "grid post-dedupe report equals distinct expectation");
        assert_eq!(new_r.phys, old_r.phys, "grid phys exact in both mirrors");
        assert_eq!(new_r.untypeds, old_r.untypeds, "grid untyped count exact in both mirrors");
        assert_eq!(new_r.frames, old_r.frames, "grid frame count exact in both mirrors");
        assert!(old_r.endpoints >= new_r.endpoints, "grid old endpoints never undercount");
        assert!(old_r.notifications >= new_r.notifications, "grid old notifications never undercount");
        assert!(old_r.cnodes >= new_r.cnodes, "grid old cnodes never undercount");
        assert_eq!(mapped_verdict(&old_c), mapped_verdict(&new_c), "grid mapped verdict unchanged by dedupe");
        if slots.iter().any(|&c| c.1 == 0) {
            with_zero += 1;
        }
        if mapped_verdict(&new_c) {
            with_mapped += 1;
        }
        let mut seen: Vec<Cand> = Vec::new();
        let mut dup = false;
        for &c in &slots {
            if c.1 != 0 && seen.contains(&c) {
                dup = true;
            }
            if c.1 != 0 {
                seen.push(c);
            }
        }
        if dup {
            with_dup += 1;
        }
    }
    assert_eq!(scenarios, 500, "grid scenario census");
    assert!(with_dup > 100, "grid reaches duplicate slots materially");
    assert!(with_zero > 100, "grid reaches zero-id slots materially");
    assert!(with_mapped > 20, "grid reaches mapped-frame slots materially");

    // Source census in destroy_cspace.
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    let guard = "if cap.object_ref != 0 && !candidates.contains(&(cap.cap_type, cap.object_ref)) {";
    assert_eq!(count(&destroy, guard), 1, "dedupe and zero guard census");
    assert_eq!(count(&destroy, "heapless::Vec<(CapType, u64), 256>"), 1, "candidate capacity census");
    assert_eq!(count(&destroy, "cspace object overflow"), 1, "candidate overflow refusal census");
    assert_eq!(count(&destroy, "untyped range overflow"), 2, "range overflow census (preflight plus Phase-3 push)");
    assert_eq!(count(&destroy, "report.phys_bytes_freed += len"), 2, "phys increment census (untyped plus frame)");
    assert_eq!(count(&destroy, "report.cnodes += 1"), 2, "cnode increment census (loop plus Phase-4 root)");
    assert_eq!(count(&destroy, "report.untypeds += 1"), 1, "untyped increment census");
    assert_eq!(count(&destroy, "report.endpoints += 1"), 1, "endpoint increment census");
    assert_eq!(count(&destroy, "report.notifications += 1"), 1, "notification increment census");
    assert_eq!(count(&destroy, "report.frames += 1"), 1, "frame increment census");
    assert_eq!(count(&destroy, "report.tcbs += 1"), 0, "tcbs never incremented (preflight refuses first)");
    assert_eq!(count(&destroy, "candidates[..index]"), 1, "range-cap distinct preflight retained");
    let guard_at = idx(&destroy, guard);
    let mapped_at = idx(&destroy, "frame still mapped (unmap before cspace destroy)");
    let p2 = window(&destroy, "// Phase 2:", "let mut report");
    assert!(guard_at < mapped_at, "dedupe precedes the mapped refusal");
    assert_eq!(count(&p2, "for &id in tree.iter()"), 1, "Phase 2 walks the tree, not the candidate list");
    assert_eq!(count(&p2, ".remove(i)"), 1, "Phase 2 clears every slot via remove");
    assert!(idx(&destroy, "// Phase 2:") > mapped_at, "mapped refusal precedes Phase 2 clearing");
    let precollect = window(&destroy, "let mut candidates:", "let mapped_frame =");
    assert_eq!(count(&precollect, ".push((cap.cap_type, cap.object_ref))"), 1, "exactly one guarded candidate push");
    assert!(destroy.contains("Dedupe on the distinct"), "dedupe documented at pre-collection");
}

// ---------------------------------------------------------------------
// (2) Mask fix precedence. Mirror order follows the snapshot lock
// in migrate_thread_core_identity: generation, assigned-equal
// early Ok, mask refusal, migrating-or-dying refusal, Ready and
// active refusal. Multiple-failure rows pin which refusal wins.
// ---------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MigOutcome {
    Ok,
    GenErr,
    MaskErr,
    MigratingErr,
    NotReadyErr,
}

fn mig_mirror(gen_ok: bool, assigned_eq: bool, mask_ok: bool, migrating_or_dying: bool, ready_ok: bool) -> MigOutcome {
    if !gen_ok {
        return MigOutcome::GenErr;
    }
    if assigned_eq {
        return MigOutcome::Ok;
    }
    if !mask_ok {
        return MigOutcome::MaskErr;
    }
    if migrating_or_dying {
        return MigOutcome::MigratingErr;
    }
    if !ready_ok {
        return MigOutcome::NotReadyErr;
    }
    MigOutcome::Ok
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CompOutcome {
    EnqueuedSource,
    MigratedReturn,
    DroppedReturn,
}

fn complete_mirror(has_target: bool, target_eq: bool, mig_ok: bool, still_source: bool) -> CompOutcome {
    if has_target && !target_eq {
        if mig_ok {
            return CompOutcome::MigratedReturn;
        }
        if !still_source {
            return CompOutcome::DroppedReturn;
        }
    }
    CompOutcome::EnqueuedSource
}

#[test]
fn lane8_wave31_mask_precedence_pin() {
    // Named multiple-failure rows.
    assert_eq!(mig_mirror(false, true, false, true, false), MigOutcome::GenErr, "generation mismatch wins over every later refusal");
    assert_eq!(mig_mirror(true, true, false, true, false), MigOutcome::Ok, "assigned-equal early Ok wins over mask, migrating and not-ready");
    assert_eq!(mig_mirror(true, true, true, true, true), MigOutcome::Ok, "assigned-equal Ok even while migrating");
    assert_eq!(mig_mirror(true, false, false, true, false), MigOutcome::MaskErr, "mask refusal wins over migrating and not-ready");
    assert_eq!(mig_mirror(true, false, false, false, false), MigOutcome::MaskErr, "mask refusal wins over not-ready");
    assert_eq!(mig_mirror(true, false, true, true, false), MigOutcome::MigratingErr, "migrating refusal wins over not-ready");
    assert_eq!(mig_mirror(true, false, true, false, false), MigOutcome::NotReadyErr, "not-ready is the last snapshot refusal");
    assert_eq!(mig_mirror(true, false, true, false, true), MigOutcome::Ok, "all snapshot checks pass");
    assert_eq!(mig_mirror(true, false, true, true, true), MigOutcome::MigratingErr, "migrating refuses even when Ready-shaped");

    // Exhaustive 32-cell sweep over (gen, assigned_eq, mask_ok,
    // migrating_or_dying, ready_ok) with precedence counts.
    let (mut c_gen, mut c_ok_early, mut c_mask, mut c_mig, mut c_notready, mut c_ok_final) = (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
    for bits in 0..32u32 {
        let gen_ok = bits & 1 != 0;
        let eq = bits & 2 != 0;
        let mask = bits & 4 != 0;
        let ing = bits & 8 != 0;
        let ready = bits & 16 != 0;
        match mig_mirror(gen_ok, eq, mask, ing, ready) {
            MigOutcome::GenErr => c_gen += 1,
            MigOutcome::MaskErr => c_mask += 1,
            MigOutcome::MigratingErr => c_mig += 1,
            MigOutcome::NotReadyErr => c_notready += 1,
            MigOutcome::Ok => {
                if gen_ok && eq {
                    c_ok_early += 1;
                } else {
                    c_ok_final += 1;
                    assert!(gen_ok && !eq && mask && !ing && ready, "final Ok is only the all-pass cell");
                }
            }
        }
        if gen_ok && eq {
            assert_eq!(mig_mirror(gen_ok, eq, mask, ing, ready), MigOutcome::Ok, "assigned-equal always Ok in sweep");
        }
    }
    assert_eq!(c_gen, 16, "generation refusal census");
    assert_eq!(c_ok_early, 8, "assigned-equal early Ok census");
    assert_eq!(c_mask, 4, "mask refusal census");
    assert_eq!(c_mig, 2, "migrating refusal census");
    assert_eq!(c_notready, 1, "not-ready refusal census");
    assert_eq!(c_ok_final, 1, "all-pass Ok census");

    // Switch-out completion mirror rows.
    assert_eq!(complete_mirror(false, false, false, false), CompOutcome::EnqueuedSource, "no migration target enqueues at source");
    assert_eq!(complete_mirror(true, true, false, false), CompOutcome::EnqueuedSource, "target equals assigned enqueues at source");
    assert_eq!(complete_mirror(true, false, true, false), CompOutcome::MigratedReturn, "successful migration returns, no source enqueue");
    assert_eq!(complete_mirror(true, false, false, true), CompOutcome::EnqueuedSource, "refused migration with guarded source falls through to enqueue");
    assert_eq!(complete_mirror(true, false, false, false), CompOutcome::DroppedReturn, "refused migration without source guard returns without enqueue");

    // Source order in migrate_thread_core_identity.
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let mig = window(&sched, "pub fn migrate_thread_core_identity(", "pub fn request_current_thread_migration(");
    let stale = idx(&mig, "stale thread identity");
    let assigned = idx(&mig, "entry.tcb.assigned_cpu as usize == target_cpu");
    let early_ok = find_after(&mig, assigned, "return Ok(());");
    let mask_at = idx(&mig, "entry.tcb.affinity_mask & (1u64 << target_cpu) == 0");
    let migrating_at = idx(&mig, "entry.tcb.is_migrating || entry.tcb.dying");
    let notready_at = idx(&mig, "only a non-running Ready thread may migrate");
    let begin_at = idx(&mig, "begin_remote_migration(thread_idx, source_cpu, target_cpu)");
    assert!(stale < assigned && assigned < early_ok && early_ok < mask_at, "order: generation, assigned-equal Ok, mask");
    assert!(mask_at < migrating_at && migrating_at < notready_at && notready_at < begin_at, "order: mask, migrating, not-ready, begin handoff");
    assert_eq!(count(&mig, "migration target is outside affinity mask"), 1, "mask refusal census in migrate");
    assert_eq!(count(&mig, "affinity_mask ="), 0, "migrate never writes the mask");
    assert_eq!(count(&sched, "outside affinity mask"), 2, "both migration doors refuse outside-mask targets");

    // complete_switch_out_record fallback census.
    let comp = window(&sched, "pub(crate) fn complete_switch_out_record(", "fn drain_push_mailbox(");
    assert_eq!(count(&sched, "migrate_thread_core_identity"), 3, "migrate name census: definition plus two call sites");
    assert_eq!(count(&sched, "pub fn migrate_thread_core_identity("), 1, "migrate definition census");
    assert_eq!(count(&comp, "migrate_thread_core_identity(idx, record.identity.generation, target as usize).is_ok()"), 1, "completion migrate call census");
    assert_eq!(count(&sched, "enqueue_ready_identity"), 3, "enqueue name census: definition plus two call sites");
    assert_eq!(count(&comp, "enqueue_ready_identity(assigned, idx, record.identity)"), 1, "completion enqueue census");
    let mig_call = idx(&comp, "migrate_thread_core_identity(idx, record.identity.generation, target as usize).is_ok()");
    let guard_start = idx(&comp, "let still_source");
    let guard = window(&comp[guard_start..], "let still_source", "if !still_source {");
    assert_eq!(count(&guard, "record.identity.matches(idx, entry.tcb.generation)"), 1, "guard identity census");
    assert_eq!(count(&guard, "!entry.tcb.is_migrating"), 1, "guard not-migrating census");
    assert_eq!(count(&guard, "map_or(false"), 1, "guard missing-entry census");
    let enq_at = idx(&comp, "enqueue_ready_identity(assigned, idx, record.identity)");
    assert!(mig_call < guard_start && guard_start < enq_at, "order: migrate call, source guard, source enqueue");
    assert_eq!(count(&comp[mig_call..guard_start], "return;"), 1, "Ok migration returns before the guard and enqueue");
    assert_eq!(count(&comp[guard_start..enq_at], "if !still_source {"), 1, "guarded fallthrough census");
}

// ---------------------------------------------------------------------
// (3) Seam census recount. Shell section is the window from the
// shell_syscall wrapper to shell_entry in init/src/main.rs.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave31_seam_census_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let shell = window(&main, "fn shell_syscall", "fn shell_entry");
    assert_eq!(count(&shell, "shell_syscall(SYS_"), 4, "shell syscall door census");
    for door in ["shell_syscall(SYS_PRINT", "shell_syscall(SYS_WAIT", "shell_syscall(SYS_SIGNAL", "shell_syscall(SYS_YIELD"] {
        assert_eq!(count(&shell, door), 1, "shell door census");
    }
    assert!(idx(&shell, "shell_syscall(SYS_PRINT") < idx(&shell, "shell_syscall(SYS_WAIT"), "shell door order print before wait");
    assert!(idx(&shell, "shell_syscall(SYS_WAIT") < idx(&shell, "shell_syscall(SYS_SIGNAL"), "shell door order wait before signal");
    assert!(idx(&shell, "shell_syscall(SYS_SIGNAL") < idx(&shell, "shell_syscall(SYS_YIELD"), "shell door order signal before yield");
    // Wave35 flip: the send-only door landed (shell_syscall7 issues
    // SYS_SEND once); reply doors stay absent until the receive wave.
    assert_eq!(count(&shell, "SYS_SEND"), 1, "shell section holds the wave35 send door only");
    // Wave36 flip: the reply door landed too (Sent-gated SYS_RECV
    // attempt; token census 3 = one asm use + two doc mentions).
    assert_eq!(count(&shell, "SYS_RECV"), 3, "shell section holds the wave36 recv door (asm + doc mentions)");
    for absent in ["SYS_CALL", "SYS_REPLY_RECV"] {
        assert_eq!(count(&shell, absent), 0, "shell section holds no call/reply-recv IPC door");
    }
    let wrapper = window(&main, "fn shell_syscall", "fn shell_print");
    assert_eq!(count(&wrapper, "\"syscall\""), 1, "single asm syscall site in the shell wrapper");
    assert_eq!(count(&wrapper, "fn shell_syscall("), 1, "shell wrapper definition census");

    // boot_vfs_server retention site (wave32 flip): one
    // construction, heap first, server retained into the static
    // for the spawned task instead of dropping at arm end.
    let boot = window(&main, "fn boot_vfs_server()", "fn sender_loop");
    assert_eq!(count(&boot, "VfsServer::new()"), 1, "boot construction census");
    assert_eq!(count(&main, "VfsServer::new()"), 1, "whole-main construction census");
    assert_eq!(count(&main, "drop(server"), 0, "no explicit drop call");
    assert!(idx(&boot, "init_heap_once();") < idx(&boot, "VfsServer::new()"), "heap initializes before construction");
    assert_eq!(count(&boot, "mount_in_namespace"), 1, "boot mount census");
    assert_eq!(count(&boot, "VFS server constructed"), 1, "boot constructed notice census");
    let arm = window(&boot, "Step::ConstructServer => {", "Step::SpawnTask =>");
    assert_eq!(count(&arm, "let mut server = VfsServer::new();"), 1, "server declared inside the construction arm");
    assert!(boot.contains("retained_server = Some(server)"), "arm retains the server for the spawn step (wave32)");
    assert!(boot.contains("VFS_SERVER_RETAINED) = Some(server)"), "spawn step stores the server in the retained static (wave32)");
    assert_eq!(count(&arm, "return"), 0, "construction arm returns no server value");
    assert_eq!(count(&boot, "CPTR_VFS_TCB"), 4, "boot window names the VFS TCB slot in retype/create/configure/start (wave32)");

    // SeamBlocked sites (wave32 flip): one qualified arm in the
    // executor covering the two remaining steps (grant/ready), one
    // enum variant in vfs_boot.rs, no literal in advance.
    assert_eq!(count(&main, "StepOutcome::SeamBlocked"), 1, "executor SeamBlocked census");
    assert_eq!(count(&main, "Step::GrantShellCap | Step::MarkReady => StepOutcome::SeamBlocked"), 0, "seam arm census covering grant/ready (wave39: grant landed, combined arm gone)");
    assert_eq!(count(&boot, "StepOutcome::SeamBlocked"), 1, "seam arm lives in boot_vfs_server");
    let vfs_boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    assert_eq!(count(&vfs_boot, "SeamBlocked"), 2, "vfs_boot SeamBlocked variant + doc mention census (wave39)");
    let advance = window(&vfs_boot, "pub fn advance(", "pub fn route(");
    assert_eq!(count(&advance, "outcome != StepOutcome::Ok"), 1, "advance treats non-Ok generically");
    assert_eq!(count(&advance, "SeamBlocked"), 0, "advance holds no seam literal");
    let plan = window(&vfs_boot, "pub const PLAN", "];");
    assert!(idx(&plan, "Step::RetypeEndpoint") < idx(&plan, "Step::ConstructServer"), "plan order retype before construct");
    assert!(idx(&plan, "Step::ConstructServer") < idx(&plan, "Step::SpawnTask"), "plan order construct before spawn");
    assert!(idx(&plan, "Step::SpawnTask") < idx(&plan, "Step::GrantShellCap"), "plan order spawn before grant");
    assert!(idx(&plan, "Step::GrantShellCap") < idx(&plan, "Step::MarkReady"), "plan order grant before ready");
}

// ---------------------------------------------------------------------
// (4) Harness recount (wave32 flip): textual ok sites in
// tools/test_first_boot_harness.sh plus loop executions derive
// the 50 count (19 singles + 7 rc-loop runs + 24 derivation-grid
// check_backend runs). The bash run is recorded in the verify doc.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave31_harness_recount_pin() {
    let harness = source_pins::read_anchor("tools/test_first_boot_harness.sh");
    let mut ok_sites = 0usize;
    for line in harness.lines() {
        if line.trim_start().starts_with("ok \"") {
            ok_sites += 1;
        }
    }
    // Wave47 lane9: +4 accel singles (--accel bogus, dry-run
    // tcg, base-runner bogus, base-runner --help): 25 -> 29.
    assert_eq!(ok_sites, 29, "textual ok site census (wave47: +4 accel singles)");
    assert_eq!(count(&harness, "ok() {"), 1, "ok helper definition census");
    assert_eq!(count(&harness, "bad() {"), 1, "bad helper definition census");
    assert_eq!(count(&harness, "first-boot harness self-tests: $pass passed, $fail failed"), 1, "summary line census");
    let loop_line = "for want_rc in 0 1 77 124 126 127 2; do";
    assert_eq!(count(&harness, loop_line), 1, "rc propagation loop census");
    let list_start = idx(&harness, "for want_rc in ") + "for want_rc in ".len();
    let list_end = find_after(&harness, list_start, "; do");
    let vals: Vec<&str> = harness[list_start..list_end].split_whitespace().collect();
    assert_eq!(vals, vec!["0", "1", "77", "124", "126", "127", "2"], "runner rc list literal");
    assert_eq!(vals.len(), 7, "loop iteration census");
    assert_eq!(ok_sites - 3 + vals.len() + 24 + 9, 66, "derived harness execution census: 26 singles plus 7 rc-loop runs plus 24 grid cases plus 9 sidecar-function cases (wave47: +4 accel singles)");
    assert_eq!(count(&harness, "runner rc $want_rc -> harness rc $want_rc via exec (no collapse)"), 1, "loop ok site census");
    assert_eq!(count(&harness, "check_backend \"backend fn:"), 24, "derivation grid case census (wave32 section 24)");
    assert_eq!(count(&harness, "STUB_RUNNER_RC=\"$want_rc\""), 1, "stub rc wiring census");
    assert_eq!(count(&harness, "runner not executable"), 1, "missing-runner guard census");
}

// ---------------------------------------------------------------------
// (5) BYE spot recount. Real vb_decide sessions: a dirty origin
// (export minted, attach-ack, one FUNC outstanding, one ping
// outstanding) and a clean origin (hello only) each dispatch Bye
// then ByeAck. Observable erasure after each step: sub-state
// EMPTY, func table empty, ping None, held export_id 0. The mint
// counter has no public accessor, so it is mirrored: entering
// Ready arms it at 1, the single dirty mint advances it to 2,
// and the source pins show neither the Bye arm nor the ByeAck arm
// writes it, giving literals 2 (dirty) and 1 (clean) at Closed.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave31_bye_erasure_pin() {
    use crate::vb_decide::{
        dispatch, VbDispatchEvent, VbDispatchOp, VbFuncCorrelation, VbHello, VbHelloNegotiated, VbSessionEvent,
        VbPingOutstanding, VbReadySubState, VbSession, VbSessionState,
    };

    fn ready_session() -> (VbSession, VbHelloNegotiated) {
        let mut s = VbSession::new();
        match s.on_hello(VbHello::new(1, 1, u32::MAX)) {
            VbSessionEvent::HelloAccepted(n) => {
                assert!(s.is_ready(), "hello accepted into Ready");
                (s, n)
            }
            other => panic!("unexpected hello event {other:?}"),
        }
    }

    fn assert_erased(s: &VbSession, label: &str) {
        assert_eq!(s.ready_sub_state(), VbReadySubState::EMPTY, "{label}: sub-state erased");
        assert_eq!(s.export_id(), 0, "{label}: held export_id erased");
        assert_eq!(s.func_correlation(), VbFuncCorrelation::EMPTY, "{label}: func table erased");
        assert!(!s.is_func_request_outstanding(7), "{label}: func id 7 forgotten");
        assert_eq!(s.outstanding_ping(), None, "{label}: ping erased");
    }

    // Dirty origin: one mint (counter mirror 1 to 2).
    let (mut dirty, negotiated) = ready_session();
    let mut dirty_counter: u64 = 1;
    assert_eq!(dirty.export_id(), 0, "dirty origin starts with no mint");
    assert_eq!(
        dispatch(&mut dirty, VbDispatchOp::Export),
        Ok(VbDispatchEvent::Accepted { op: VbDispatchOp::Export, negotiated }),
        "dirty export accepted"
    );
    dirty_counter += 1;
    assert_eq!(dirty_counter, 2, "dirty counter mirror after one mint");
    assert_eq!(dirty.export_id(), 1, "dirty held export_id is the minted 1");
    assert_eq!(
        dispatch(&mut dirty, VbDispatchOp::AttachAck),
        Ok(VbDispatchEvent::Accepted { op: VbDispatchOp::AttachAck, negotiated }),
        "dirty attach-ack accepted"
    );
    assert_eq!(
        dispatch(&mut dirty, VbDispatchOp::FuncReq { request_id: 7 }),
        Ok(VbDispatchEvent::Accepted { op: VbDispatchOp::FuncReq { request_id: 7 }, negotiated }),
        "dirty func request accepted"
    );
    assert_eq!(
        dispatch(&mut dirty, VbDispatchOp::Ping { tag: 3, nonce: 9 }),
        Ok(VbDispatchEvent::Accepted { op: VbDispatchOp::Ping { tag: 3, nonce: 9 }, negotiated }),
        "dirty ping accepted"
    );
    assert_eq!(
        dirty.ready_sub_state(),
        VbReadySubState { attached: true, attach_acknowledged: true, exported: true, tagged: true, export_id: 1 },
        "dirty pre-Bye sub-state literal"
    );
    assert!(dirty.is_func_request_outstanding(7), "dirty func 7 outstanding pre-Bye");
    assert_eq!(dirty.func_correlation().len(), 1, "dirty func table holds one id pre-Bye");
    assert_eq!(dirty.outstanding_ping(), Some(VbPingOutstanding { tag: 3, nonce: 9 }), "dirty ping outstanding pre-Bye");

    assert_eq!(
        dispatch(&mut dirty, VbDispatchOp::Bye),
        Ok(VbDispatchEvent::ByeAccepted { negotiated }),
        "dirty Bye accepted"
    );
    assert_eq!(
        dirty.state(),
        VbSessionState::AwaitingByeAck { version: negotiated.version, features: negotiated.features },
        "dirty Bye lands in AwaitingByeAck"
    );
    assert!(dirty.is_awaiting_bye_ack(), "dirty awaiting flag after Bye");
    assert_eq!(dirty.negotiated(), Some(negotiated), "negotiation held through AwaitingByeAck");
    assert_erased(&dirty, "dirty after Bye");
    assert_eq!(dirty_counter, 2, "dirty counter mirror unmoved by Bye");

    assert_eq!(
        dispatch(&mut dirty, VbDispatchOp::ByeAck),
        Ok(VbDispatchEvent::ByeAckAccepted { negotiated }),
        "dirty ByeAck confirm accepted"
    );
    assert_eq!(dirty.state(), VbSessionState::Closed, "dirty ByeAck lands in Closed");
    assert!(dirty.is_closed(), "dirty closed flag after confirm");
    assert_eq!(dirty.negotiated(), None, "negotiation gone at Closed");
    assert_erased(&dirty, "dirty after ByeAck");
    assert_eq!(dirty_counter, 2, "dirty counter literal at Closed stays 2 (one mint consumed)");

    // Clean origin: hello only, counter mirror stays 1.
    let (mut clean, clean_negotiated) = ready_session();
    assert_eq!(clean_negotiated, negotiated, "both origins negotiate identically");
    let clean_counter: u64 = 1;
    assert_eq!(clean.export_id(), 0, "clean origin holds no mint");
    assert_eq!(clean.ready_sub_state(), VbReadySubState::EMPTY, "clean origin starts erased-shaped");
    assert_eq!(
        dispatch(&mut clean, VbDispatchOp::Bye),
        Ok(VbDispatchEvent::ByeAccepted { negotiated: clean_negotiated }),
        "clean Bye accepted"
    );
    assert_erased(&clean, "clean after Bye");
    assert_eq!(
        dispatch(&mut clean, VbDispatchOp::ByeAck),
        Ok(VbDispatchEvent::ByeAckAccepted { negotiated: clean_negotiated }),
        "clean ByeAck confirm accepted"
    );
    assert_eq!(clean.state(), VbSessionState::Closed, "clean ByeAck lands in Closed");
    assert_erased(&clean, "clean after ByeAck");
    assert_eq!(clean_counter, 1, "clean counter literal at Closed stays 1 (no mint ever)");

    // Source census in the production region of vb_decide.rs.
    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    let prod_end = vb.find("#[cfg(test)]").expect("test region marker");
    let prod = &vb[..prod_end];
    let bye_arm = window(prod, "VbDispatchOp::Bye => {", "VbDispatchOp::Export |");
    assert!(idx(&bye_arm, "VbSessionState::AwaitingByeAck { version, features }") < idx(&bye_arm, "session.sub_state = VbReadySubState::EMPTY"), "Bye arm order: state before sub-state erasure");
    assert!(idx(&bye_arm, "session.sub_state = VbReadySubState::EMPTY") < idx(&bye_arm, "session.func_correlation.clear()"), "Bye arm order: sub-state before func clear");
    assert!(idx(&bye_arm, "session.func_correlation.clear()") < idx(&bye_arm, "session.ping_outstanding = None"), "Bye arm order: func clear before ping erase");
    assert_eq!(count(&bye_arm, "session.sub_state = VbReadySubState::EMPTY"), 1, "Bye arm sub-state census");
    assert_eq!(count(&bye_arm, "session.func_correlation.clear()"), 1, "Bye arm func census");
    assert_eq!(count(&bye_arm, "session.ping_outstanding = None"), 1, "Bye arm ping census");
    assert_eq!(count(&bye_arm, "next_export_id"), 0, "Bye arm never writes the mint counter");

    let byeack_start = idx(prod, "VbDispatchOp::ByeAck => {");
    let byeack_arm = window(&prod[byeack_start..], "VbDispatchOp::ByeAck => {", "_ => Err(VbDispatchError::BadState");
    assert!(idx(&byeack_arm, "VbSessionState::Closed") < idx(&byeack_arm, "session.sub_state = VbReadySubState::EMPTY"), "ByeAck arm order: state before sub-state erasure");
    assert!(idx(&byeack_arm, "session.sub_state = VbReadySubState::EMPTY") < idx(&byeack_arm, "session.func_correlation.clear()"), "ByeAck arm order: sub-state before func clear");
    assert!(idx(&byeack_arm, "session.func_correlation.clear()") < idx(&byeack_arm, "session.ping_outstanding = None"), "ByeAck arm order: func clear before ping erase");
    assert_eq!(count(&byeack_arm, "session.sub_state = VbReadySubState::EMPTY"), 1, "ByeAck arm sub-state census");
    assert_eq!(count(&byeack_arm, "session.func_correlation.clear()"), 1, "ByeAck arm func census");
    assert_eq!(count(&byeack_arm, "session.ping_outstanding = None"), 1, "ByeAck arm ping census");
    assert_eq!(count(&byeack_arm, "next_export_id"), 0, "ByeAck arm never writes the mint counter");
    assert_eq!(count(&prod, "next_export_id = 1"), 1, "counter re-arm census (Ready entry)");
    assert_eq!(count(&prod, "next_export_id: 1,"), 1, "counter init census (new)");
    assert_eq!(count(&prod, "session.next_export_id = session.next_export_id.saturating_add(1);"), 1, "mint advance census");
}
