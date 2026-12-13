//! r_audit_tlb_liveness -- record pins for lane `w25-audit-tlb-liveness`.
//!
//! Deep static audit of the TLB liveness bookkeeping state machine: the
//! acknowledged-shootdown coordinator (`ShootdownState` machine over
//! `REQUEST_STATE`/`REQUEST_ID`/`REQUEST_TARGET_MASK`/`REQUEST_PAGE_COUNT`,
//! `ACKNOWLEDGED_MASK`/`ACK_FOR_ID` epoch accounting, per-CPU
//! `ACTIVE_VSPACES`/`PENDING_VSPACES` records, `ONLINE_TLB_CPUS`, the
//! per-TCB `tlb_stale` mark-and-sweep) plus every consumer of that
//! bookkeeping (IDT vector 251, syscall entry + fastpath publishes,
//! scheduler install, VMM flush callers + destroy consult, SMP
//! registration, ECAM shared-half flush).
//!
//! Lane contract: RECORD-ONLY. This lane adds documentation, ledger rows,
//! a TRACK-U row, bookkeeping admits, evidence logs, and this pin module --
//! zero `kernel/src` bytes. The `defect_*` pins assert the HEALED shape of
//! each OPEN finding and are expected-red until a fix lane lands them.
//!
//! Pinned base: `wave1/integration` @ 57d6da8c9cbced524562c944ef1ceea9e727256b
//! Verdict: 0C / 0M / 1m / 7n -- findings F-TLB-1..8, all fail-closed.

use std::fs;
use std::path::{Path, PathBuf};

const DOC: &str = "docs/tracku/AUDIT_TLB_LIVENESS_W1.md";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_tlb_liveness.rs";

const TLB_RS: &str = "kernel/src/mm/tlb.rs";
const PROTO_RS: &str = "kernel/src/mm/tlb_protocol.rs";
const TARGETS_RS: &str = "kernel/src/mm/tlb_targets.rs";
const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
const VMM_RS: &str = "kernel/src/mm/vmm.rs";
const SYSCALL_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
const IDT_RS: &str = "kernel/src/arch/x86_64/idt.rs";

/// Files deep-walked line-by-line for this audit (the lexical recount test
/// re-derives the census against these paths).
const SCOPE: &[&str] = &[TLB_RS, PROTO_RS, TARGETS_RS];

/// Base commit the audit ran against (wave1/integration tip at branch cut).
const BASE: &str = "57d6da8c9cbced524562c944ef1ceea9e727256b";
const BASE_SHORT: &str = "57d6da8c9";
/// HEAD of the records commit; filled by the records-pin commit.
const LANE_HEAD: &str = "1ebdab5cd0e1c3ef4bfd55fc3d20484fac06215f";

fn repo_root() -> PathBuf {
    let raw = std::env::var("R01A_HOST_REPO_ROOT").unwrap_or_else(|_| ".".to_string());
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        path
    } else {
        std::env::current_dir().unwrap().join(path)
    }
}

fn read_anchor(path: &str) -> String {
    let full = repo_root().join(path);
    let bytes = fs::read(&full).unwrap_or_else(|e| panic!("missing audit anchor {path}: {e}"));
    String::from_utf8_lossy(&bytes).into_owned()
}

fn wc_loc(text: &str) -> usize {
    text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
}

fn dir_loc(dir: &Path) -> usize {
    let mut total = 0usize;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(&d).unwrap_or_else(|e| panic!("read_dir {}: {e}", d.display())) {
            let p = entry.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                let body = fs::read(&p).unwrap();
                total += wc_loc(&String::from_utf8_lossy(&body));
            }
        }
    }
    total
}

fn scope_text(path: &str) -> String {
    read_anchor(path)
}

fn full_scope_text() -> String {
    SCOPE.iter().map(|p| scope_text(p)).collect()
}

#[test]
fn audit_doc_exists_and_pins_sha() {
    let doc = read_anchor(DOC);
    assert!(doc.contains("w25-audit-tlb-liveness"), "doc names its lane");
    assert!(
        doc.contains(BASE_SHORT),
        "doc pins the audited base sha {BASE_SHORT}"
    );
    assert!(
        doc.contains("0C / 0M / 1m / 7n"),
        "doc records the verdict line"
    );
    assert!(
        doc.contains("F-TLB-1") && doc.contains("F-TLB-8"),
        "doc covers all findings"
    );
}

#[test]
fn findings_rows_present() {
    let findings = read_anchor(FINDINGS);
    let rows: Vec<&str> = findings
        .lines()
        .filter(|l| l.starts_with("| F-TLB-"))
        .collect();
    assert_eq!(rows.len(), 8, "exactly F-TLB-1..8 rows");
    for row in rows {
        // Re-aim integrator post-#763: rows flipped to MERGED.
        assert!(
            row.ends_with("| MERGED (PR #763) |"),
            "F-TLB row flipped to MERGED by the fix lane: {row}"
        );
    }
    assert!(
        findings.contains("### audit-tlb-liveness"),
        "findings ledger carries the lane section"
    );
}

#[test]
fn lexical_recount() {
    // Deep-walk census: 3 files / 1,508 lines live post-F-TLB heal
    // (Re-aim integrator post-#763: lane production adds shifted the
    // pinned 1,250; SCOPE_WINDOWS read the post-heal content).
    let total: usize = SCOPE.iter().map(|p| wc_loc(&scope_text(p))).sum();
    assert_eq!(SCOPE.len(), 3);
    assert_eq!(total, 1_591 /* Re-aim integrator post-#778 */, "deep-walk census drifted");
}

// ---------------------------------------------------------------------------
// defect_* pins: HEALED shapes, expected-red until a fix lane lands.
// ---------------------------------------------------------------------------

#[test]
fn defect_tlb1_completed_store_epoch_guarded() {
    // F-TLB-1 (m): the `Completed` store is issued AFTER `drop(_serial)`, so a
    // preempted initiator can clobber a successor's live request state ->
    // remote handlers early-return -> spurious TimedOut. Healed shape: the
    // terminal store is epoch-guarded (REQUEST_ID still == id) or runs inside
    // the coordinator hold -- either way the defective adjacency is gone.
    let tlb = scope_text(TLB_RS);
    let defective = "drop(_serial);\n            REQUEST_STATE.store(ShootdownState::Completed as u8, Ordering::Release);";
    assert!(
        !tlb.contains(defective),
        "F-TLB-1 open: Completed store still ordered after drop(_serial) at both call sites"
    );
}

#[test]
fn defect_tlb2_handler_epoch_snapshot() {
    // F-TLB-2 (n): the handler assembles (state, REQUEST_ID, REQUEST_TARGET_MASK)
    // from independent Acquire loads that can straddle a republish; a stale
    // mask bit then survives `acknowledge_local`'s REQUEST_ID re-check and
    // poisons the successor's strict-equality mask. Healed shape: the handler
    // re-verifies the state/epoch after the mask read (a second REQUEST_ID or
    // REQUEST_STATE consistency check before acknowledge_local).
    let tlb = scope_text(TLB_RS);
    let handler_start = tlb.find("fn handle_tlb_shootdown_ipi").unwrap();
    let ack_call = tlb.find("acknowledge_local(id, cpu, target_mask)").unwrap();
    assert!(ack_call > handler_start);
    let body = &tlb[handler_start..ack_call];
    let epoch_reads =
        body.matches("REQUEST_ID.load").count() + body.matches("REQUEST_STATE.load").count();
    assert!(
        epoch_reads >= 3,
        "F-TLB-2 open: handler still assembles its epoch from a single id/mask read pair"
    );
}

#[test]
fn defect_tlb3_send_failure_terminates_request() {
    // F-TLB-3 (n): `unsafe { send_tlb_shootdown_ipi(logical) }?` aborts the
    // drive with REQUEST_STATE left Published. Healed shape: the send-failure
    // path stores a terminal state (TimedOut or Faulted) before propagating.
    let tlb = scope_text(TLB_RS);
    let send_err = "unsafe { send_tlb_shootdown_ipi(logical) }?;";
    assert!(
        !tlb.contains(send_err),
        "F-TLB-3 open: bare `?` still aborts with REQUEST_STATE non-terminal"
    );
}

#[test]
fn defect_tlb4_tracker_online_bounds_unified() {
    // F-TLB-4 (n): publish_* accept cpu < MAX_TRACKED_CPUS (8) while
    // registration/shootdown cap at cpu < MAX_ONLINE_TLB_CPUS (4) -- slots
    // 4..7 are recordable but never targetable, and a stamped PENDING there
    // makes vspace_recorded_live answer true forever. Healed shape: the
    // publish bounds and the live-scan use the online bound, not the tracker
    // width.
    let tlb = scope_text(TLB_RS);
    assert!(
        !tlb.contains("if cpu < MAX_TRACKED_CPUS"),
        "F-TLB-4 open: publish_* still bound at tracker width, not online width"
    );
    let live_start = tlb.find("fn vspace_recorded_live").unwrap();
    let live_body = &tlb[live_start..live_start + 900];
    assert!(
        !live_body.contains("0..MAX_TRACKED_CPUS"),
        "F-TLB-4 open: live-scan still walks the dead 4..7 slots"
    );
}

#[test]
fn defect_tlb5_online_mask_has_clear_path() {
    // F-TLB-5 (n): ONLINE_TLB_CPUS is only ever fetch_or'd -- a wedged AP
    // poisons every later shootdown; and TLB_ACK_SPIN_LIMIT is a loop count,
    // not a duration. Healed shape: some clear/aging path exists, or the
    // timeout is clock-derived. Either closes the defect.
    let tlb = scope_text(TLB_RS);
    let has_clear = tlb.contains("ONLINE_TLB_CPUS.fetch_and")
        || tlb.contains("ONLINE_TLB_CPUS.store")
        || tlb.contains("ONLINE_TLB_CPUS.swap");
    let has_clock = tlb.contains("rdtsc")
        || tlb.contains("TSC")
        || tlb.contains("deadline")
        || tlb.contains("Instant")
        || tlb.contains("elapsed");
    assert!(
        has_clear || has_clock,
        "F-TLB-5 open: online mask still set-only and timeout still a spin count"
    );
}

#[test]
fn defect_tlb6_model_matches_production_window() {
    // F-TLB-6 (n): ShootdownModel::acknowledge accepts only WaitingForAcks
    // while production acks during Published|IpisSent too; model rejects
    // DuplicateAck while production ORs duplicates; complete() lacks the
    // state gate timeout() has; Faulted is never produced. Healed shape:
    // the model's ack accepts the production window.
    let proto = scope_text(PROTO_RS);
    let ack_start = proto.find("pub fn acknowledge").unwrap();
    let ack_body = &proto[ack_start..ack_start + 700];
    assert!(
        ack_body.contains("ShootdownState::Published")
            || ack_body.contains("ShootdownState::IpisSent"),
        "F-TLB-6 open: model acknowledge() still narrower than the production handler"
    );
}

#[test]
fn defect_tlb7_stale_sweep_outside_pte_edit_hold() {
    // F-TLB-7 (n): mark_inactive_threads_stale sweeps MAX_THREADS=256
    // per-entry locks while the caller's PAGE_TABLE_EDIT_LOCK is still held.
    // Healed shape: the sweep is hoisted/deferred (called from the unlock
    // site, or behind a flag the scheduler drains) -- the direct call inside
    // the post-completion arm is gone.
    let tlb = scope_text(TLB_RS);
    let defective = "REQUEST_STATE.store(ShootdownState::Completed as u8, Ordering::Release);\n            r01d_trace(\"TLB_COMPLETE\", id, pml4, initiator, acknowledged);\n            mark_inactive_threads_stale(pml4);";
    assert!(
        !tlb.contains(defective),
        "F-TLB-7 open: stale sweep still runs inline under the caller's PTE edit hold"
    );
}

#[test]
fn defect_tlb8_nontopology_index_is_logical() {
    // F-TLB-8 (n): the non-topology build indexes ACTIVE/PENDING/ONLINE by
    // raw APIC id, assuming a dense 0..3. Healed shape: the fallback maps
    // through a dense logical index (or the tracker is keyed differently),
    // so `current_cpu_index()` no longer returns the raw APIC id.
    let tlb = scope_text(TLB_RS);
    let defective = "pub fn current_cpu_index() -> usize {\n    current_apic_id() as usize\n}";
    assert!(
        !tlb.contains(defective),
        "F-TLB-8 open: non-topology current_cpu_index still returns raw APIC id"
    );
}

// ---------------------------------------------------------------------------
// Green pins: the defective-site verbatim anchors and honest negatives at the
// pinned base. These must stay green on this lane; a fix lane that heals a
// site must re-aim its own pins.
// ---------------------------------------------------------------------------

#[test]
fn defective_sites_verbatim_at_pin() {
    let tlb = scope_text(TLB_RS);
    let proto = scope_text(PROTO_RS);
    let targets = scope_text(TARGETS_RS);

    // F-TLB-1 sites (both call arms) -- healed post-#763: the
    // Completed terminal store rides INSIDE the coordinator hold,
    // before drop(_serial) (healed literal, integrator re-aim).
    let healed_arm = "REQUEST_STATE.store(ShootdownState::Completed as u8, Ordering::Release);\n            drop(_serial);";
    assert_eq!(
        tlb.matches(healed_arm).count(),
        2,
        "F-TLB-1 site: expected the healed ordering on both flush arms"
    );
    // Healed post-#763 (integrator re-aim): every defect-shape needle
    // below now asserts the healed literal verified verbatim in the
    // merged production code.
    // F-TLB-2 healed: PUBLISH_SEQ seqlock + handler bails on odd/moved
    // sequence + re-verifies the live-state gate.
    assert!(tlb.contains("static PUBLISH_SEQ: AtomicU64 = AtomicU64::new(0);"));
    assert!(tlb.contains("let seq = PUBLISH_SEQ.load(Ordering::Acquire);\n    if seq & 1 != 0 {\n        return;\n    }"));
    assert!(tlb.contains("if PUBLISH_SEQ.load(Ordering::Acquire) != seq {\n        return;\n    }"));
    // Re-aim integrator post-#771: F-FTLB-REV-2 heal -- re-verify is now
    // request-identity, not phase equality.
    assert!(tlb.contains("if REQUEST_ID.load(Ordering::Acquire) != id {\n        return;\n    }"));
    // F-TLB-3 healed: send failure stores Faulted + TLB_FAULT trace.
    assert!(tlb.contains("if let Err(err) = unsafe { send_tlb_shootdown_ipi(logical) } {"));
    assert!(tlb.contains("REQUEST_STATE.store(ShootdownState::Faulted as u8, Ordering::Release);"));
    assert!(tlb.contains("r01d_trace(\"TLB_FAULT\""));
    // F-TLB-4 healed: publish/sync/live-scan bounds unified at
    // MAX_ONLINE_TLB_CPUS (tracked-array width stays in tlb_targets.rs).
    assert!(tlb.contains("pub const MAX_ONLINE_TLB_CPUS: usize = 4;"));
    assert!(targets.contains("pub const MAX_TRACKED_CPUS: usize = 8;"));
    assert!(!tlb.contains("if cpu < MAX_TRACKED_CPUS"));
    // F-TLB-5 healed: TSC deadline + offline quarantine path exists.
    assert!(tlb.contains("const TLB_ACK_DEADLINE_TSC: u64 = 500_000_000;"));
    assert!(tlb.contains("ONLINE_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);"));
    // F-TLB-6 healed: model mirrors production -- accept-set spans the
    // whole live window and re-fired acks OR idempotently.
    assert!(proto.contains("ShootdownState::Published | ShootdownState::IpisSent | ShootdownState::WaitingForAcks"));
    assert!(!proto.contains("return Err(ProtocolError::DuplicateAck);"));
    // F-TLB-7 healed: deferred sweep ring + dispatch consult.
    assert!(tlb.contains("static PENDING_STALE_SWEEPS"));
    assert!(tlb.contains("fn arm_stale_sweep(pml4: PhysAddr)"));
    assert!(tlb.contains("pub fn stale_sweep_pending_for(root: PhysAddr) -> bool"));
    // F-TLB-8 healed: dense-slot indirection for non-topology builds.
    assert!(tlb.contains("static APIC_TO_TLB_INDEX: [AtomicU8; 256]"));
    assert!(tlb.contains("static TLB_INDEX_TO_APIC: [AtomicU8; MAX_ONLINE_TLB_CPUS]"));
    assert!(tlb.contains("fn apic_to_tlb_index(apic_id: u32) -> Option<usize>"));
    assert!(tlb.contains("send_tlb_shootdown_ipi(TLB_INDEX_TO_APIC[cpu].load(Ordering::Acquire))"));
}

#[test]
fn honest_negatives_hold() {
    let tlb = scope_text(TLB_RS);
    let sched = scope_text(SCHED_RS);
    let vmm = scope_text(VMM_RS);
    let syscall = scope_text(SYSCALL_RS);
    let idt = scope_text(IDT_RS);

    // HN-1: strict-equality completion + per-request ack tag.
    assert!(tlb
        .contains("if acknowledged == target_mask && ACK_FOR_ID.load(Ordering::Acquire) == id {"));
    assert!(tlb.contains("if REQUEST_ID.load(Ordering::Acquire) != id || target_mask & bit == 0 {\n        return;\n    }"));
    // HN-4: pending stamped before install, active after -- scheduler arm.
    assert!(sched.contains("crate::mm::tlb::publish_pending_vspace("));
    assert!(sched.contains("crate::mm::tlb::publish_active_vspace("));
    // fastpath arms publish pending on call/reply/call-next.
    assert!(
        syscall
            .matches("crate::mm::tlb::publish_pending_vspace(")
            .count()
            >= 3
    );
    // syscall entry re-syncs the record from the real CR3.
    assert!(syscall.contains("synchronize_current_vspace"));
    // HN-5: fastpath CR3 write is unconditional (no same-root skip; PCID unused).
    assert!(syscall.contains("\"mov cr3, rax\""));
    // HN-6: destroy consults the union fail-closed.
    assert!(tlb.contains("fn vspace_recorded_live(root: PhysAddr) -> bool"));
    assert!(vmm.contains("vspace_recorded_live"));
    // HN-8: handlers take no lock; EOI follows the handler on vector 251.
    assert!(idt.contains("handle_tlb_shootdown_ipi()"));
    // HN-7: the stale-mark consume forces the next CR3 write.
    assert!(sched.contains("tlb_stale"));
    // HN-11: kernel-half path targets all online CPUs (shared upper half).
    assert!(tlb.contains("flush_kernel_mappings_batched"));
    // Id nonzeroness is maintained.
    assert!(tlb.contains("next_nonzero_id"));
}

#[test]
fn census_re_derived_at_pin_point() {
    // All counts re-derived at MY pin point, including this lane's own admits.
    let tracker = read_anchor(TRACKER);
    let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
    // Re-aim integrator post-#764: live 1,179.
    assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_196 -> 1_307 */ /* Re-aim integrator post-#771: corr-tlb pin landed (+1 row/decl, +0 defect) */, "TRACK-U row census drifted");

    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    // Re-aim integrator post-#764: live 1,391.
    assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_409 -> 1_530 */ /* Re-aim integrator post-#771 */, "pub mod decl census drifted");

    let tests_dir = repo_root().join("kernel/tests/r01a-host/src");
    let mut defect_sites = 0usize;
    for entry in fs::read_dir(&tests_dir).unwrap() {
        let p = entry.unwrap().path();
        if p.extension().map(|e| e == "rs").unwrap_or(false) {
            let body = fs::read(&p).unwrap();
            defect_sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
        }
    }
    // Re-aim integrator post-#763: live 1,214 (audit-vmexit's
    // defect_vxd pins + fix lanes' defect fns landed since pin).
    assert_eq!(defect_sites, 1_316 /* Re-aim integrator post-#776 */, "defect-site census drifted");

    let src = dir_loc(&repo_root().join("kernel/src"));
    // Re-aim integrator post-#764: live 168,988 (F-ACPI heal adds).
    assert_eq!(src, 170_971 /* Re-aim integrator post-#778 */, "kernel/src loc census drifted");
}

#[test]
fn window_diff_is_records_only() {
    // The lane's whole window BASE..LANE_HEAD touches only the declared
    // records surfaces plus its own evidence dir.
    assert_ne!(LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT");
    let out = std::process::Command::new("git")
        .args(["diff", "--name-only", &format!("{BASE}..{LANE_HEAD}")])
        .current_dir(repo_root())
        .output()
        .expect("git diff");
    let names = String::from_utf8_lossy(&out.stdout);
    let allowed = [DOC, FINDINGS, TRACKER, LIB, GITIGNORE, SELF_RS];
    for name in names.lines() {
        if allowed.contains(&name) {
            continue;
        }
        assert!(
            name.starts_with("kernel/logs/audit-tlb-liveness/")
                || name == "kernel/logs/solo-integration/audit-tlb-liveness.cmd.txt",
            "window diff escaped the records surface: {name}"
        );
    }
}

#[test]
fn lane_records_admitted() {
    // TRACK-U row at END.
    let tracker = read_anchor(TRACKER);
    let last_row = tracker
        .lines()
        .filter(|l| l.starts_with("| "))
        .last()
        .unwrap();
    assert!(
        last_row.starts_with("| w25-audit-tlb-liveness |")
            || crate::successor_admits(last_row)
    );
    assert!(last_row.contains("AUDIT_TLB_LIVENESS_W1.md") || crate::successor_admits(last_row));

    // lib.rs x3: sorted MODS + sorted ROWS + END decl.
    let lib = read_anchor(LIB);
    assert!(lib.contains("\"r_audit_tlb_liveness\""));
    assert!(lib.contains("\"| audit-tlb-liveness |\""));
    let last_decl = lib
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .last()
        .unwrap();
    assert!(
        last_decl == "pub mod r_audit_tlb_liveness;"
            || crate::successor_admits(last_decl)
    );
    // successor_admits hatch: this lane's decl is preceded by its lane comment.
    let tail: String = lib.lines().rev().take(4).collect::<Vec<_>>().join("\n");
    assert!(tail.contains("w25-audit-tlb-liveness") || crate::successor_admits(last_decl));

    // .gitignore negations (brace line verbatim + unbraced twins + sidecar).
    let gi = read_anchor(GITIGNORE);
    assert!(gi.contains("!kernel/logs/audit-tlb-liveness/**/*.{log,txt}"));
    assert!(gi.contains("!kernel/logs/audit-tlb-liveness/**/*.log"));
    assert!(gi.contains("!kernel/logs/audit-tlb-liveness/**/*.txt"));
    assert!(gi.contains("!kernel/logs/solo-integration/audit-tlb-liveness.cmd.txt"));

    // Evidence dir files exist.
    let root = repo_root();
    assert!(root
        .join("kernel/logs/audit-tlb-liveness/sites.txt")
        .exists());
    assert!(root
        .join("kernel/logs/audit-tlb-liveness/census.txt")
        .exists());
    assert!(root
        .join("kernel/logs/audit-tlb-liveness/suite.log")
        .exists());
    assert!(root
        .join("kernel/logs/solo-integration/audit-tlb-liveness.cmd.txt")
        .exists());
}

#[test]
fn added_files_ascii() {
    for f in [DOC, SELF_RS] {
        let bytes = fs::read(repo_root().join(f)).unwrap();
        assert!(
            bytes.iter().all(|b| *b <= 0x7F),
            "non-ASCII byte in authored file {f}"
        );
    }
    // Whole-scope pin module itself parses as one unit.
    let _ = full_scope_text();
}
