//! Lane 8 Wave-26 (fresh verification of integrated tip "08077b1f6"):
//! adversarial pins for four items. (1) destroy_cspace pre-collect
//! preflight (Lane 3 proc25): the 256-candidate overflow and the
//! mapped refusal now fire BEFORE Phase 2 slot clearing and before
//! the CDT lock, under the single entry CAP_SPACE guard (CDT only
//! in Phase 2). Duplicate candidates (same object in two slots)
//! have no dedup, but both PMM-free arms are extent-guarded so a
//! duplicate cannot double-free phys; Endpoint/Notification report
//! counts are unguarded (LOW overcount, recorded). (2) Locked
//! release variant (Lane 7 sec24): at all three do_switch_inner
//! sites q is the caller-held CORE_QUEUES[cpu] guard, proven per
//! door (yield/timer two-step, block, suspend, fastpath), and
//! push_ready_checked_inner refuses wrong-cpu identities twice
//! before linking; the execute_switch unlocked site is unchanged
//! and holds no queue lock. (3) emit_display census (Lane 1
//! shell24): exhaustive classification of every production emit(
//! site in shell_filecmds.rs; all variable message bytes go
//! through emit_display, run_cat file bytes stay verbatim data.
//! (4) E820 map (Lane 4 linuxboot25): independent recompute from
//! vmx/linux_boot literals (entries, types, sum, ACPI chain in
//! the reserved entry), cross-checked against compiled constants.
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

fn destroy_window(space: &str) -> &str {
    window(space, "pub fn destroy_cspace(", "impl CapabilitySpace {")
}

// ---------------------------------------------------------------------
// (1a) Overflow-before-clear: candidates are pre-collected read-only
//      into a fixed 256 vec; the overflow refusal precedes Phase 2,
//      the only CDT lock, the only slot-clear remove, and Phase 3
//      frees. The pre-collect window mutates nothing.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave26_precollect_overflow_before_clear_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = destroy_window(&space);
    assert!(
        destroy.contains("heapless::Vec<(CapType, u64), 256>"),
        "candidates vec capacity is the 256 object bound"
    );
    let precollect = window(
        &destroy,
        "let mut candidates:",
        "let mapped_frame =",
    );
    assert_eq!(
        count(precollect, ".push((cap.cap_type, cap.object_ref))"),
        1,
        "exactly one candidate push, in pre-collect"
    );
    assert_eq!(
        count(precollect, ".map_err(|_| \"cspace object overflow\")?;"),
        1,
        "the overflow refusal lives in pre-collect"
    );
    assert!(
        precollect.contains("let Some(cnode) = space.cnode(id) else"),
        "pre-collect reads through the shared cnode accessor"
    );
    for forbidden in ["cnode_mut", ".remove(", "CDT.lock()", "cdt.revoke", ".free("] {
        assert!(
            !precollect.contains(forbidden),
            "pre-collect must be read-only, found {forbidden}"
        );
    }
    let overflow_at = destroy.find("cspace object overflow").expect("overflow");
    let phase2_at = destroy.find("Phase 2:").expect("phase 2");
    let cdt_at = destroy.find("CDT.lock()").expect("cdt lock");
    let remove_at = destroy.find("cnode.remove(i)").expect("slot clear");
    let phase3_at = destroy.find("Phase 3:").expect("phase 3");
    let refusal_at = destroy
        .find("frame still mapped (unmap before cspace destroy)")
        .expect("mapped refusal");
    assert!(
        overflow_at < phase2_at && overflow_at < cdt_at && overflow_at < remove_at && overflow_at < phase3_at,
        "candidate overflow must refuse before CDT, clearing, and frees"
    );
    assert!(
        overflow_at < refusal_at && refusal_at < phase2_at,
        "collect (with overflow) then mapped refusal, both before Phase 2"
    );
    assert_eq!(count(destroy, "cspace object overflow"), 1, "one overflow refusal");
    assert_eq!(count(destroy, "cnode.remove(i)"), 1, "one slot-clear site, in Phase 2");
}

// ---------------------------------------------------------------------
// (1b) Lock scope re-verify: CAP_SPACE is taken once at entry and
//      held across pre-collect, refusal, Phase 2, and Phase 3 frees
//      (guard never dropped); CDT is taken exactly once, inside
//      the Phase 2 block, never in pre-collect or Phase 3.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave26_destroy_lock_scope_reverify_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = destroy_window(&space);
    assert_eq!(count(destroy, "CAP_SPACE.lock()"), 1, "CAP_SPACE taken once");
    let lock_at = destroy.find("CAP_SPACE.lock()").expect("entry lock");
    assert!(lock_at < 200, "lock is the first statement of destroy_cspace");
    assert!(
        !destroy.contains("drop(space)") && !destroy.contains("drop(cap_space)"),
        "the CAP_SPACE guard is never dropped inside destroy"
    );
    assert_eq!(count(destroy, "CDT.lock()"), 1, "CDT taken exactly once");
    let cdt_at = destroy.find("CDT.lock()").expect("cdt lock");
    let phase2_at = destroy.find("Phase 2:").expect("phase 2");
    let phase3_at = destroy.find("Phase 3:").expect("phase 3");
    assert!(
        phase2_at < cdt_at && cdt_at < phase3_at,
        "the sole CDT lock sits inside Phase 2"
    );
    // Frees happen after the entry lock in the same guard scope:
    // both PMM free sites are textually after lock_at with no
    // intervening drop token (drop absence asserted above).
    let untyped_free = destroy.find("free(base, (size_bits - 12) as usize)").expect("untyped PMM free");
    let frame_free = destroy.find("free(phys, order)").expect("frame PMM free");
    assert!(lock_at < untyped_free && lock_at < frame_free, "frees run under the entry guard");
    // Pre-collect and Phase 3 never take CDT (count is one total).
    let precollect = window(&destroy, "let mut candidates:", "let mapped_frame =");
    let phase3 = &destroy[phase3_at..];
    assert!(!precollect.contains("CDT.lock()"), "no CDT in pre-collect");
    assert!(!phase3.contains("CDT.lock()"), "no CDT in Phase 3 frees");
}

// ---------------------------------------------------------------------
// (1c) Duplicate candidates (wave-31 flip): pre-collect now dedupes
//      on the distinct (type, id) pair, so an aliased object enters
//      candidates once and report counters stay exact. The Phase-3
//      extent guards below are retained defense in depth. Double
//      PMM free remains impossible: the untyped
//      arm re-reads the extent through space.untyped() and only
//      frees inside if-let-Some, and the frame arm re-reads through
//      .get().and_then(as_ref) under the same guard; the first pass
//      clears the registry slot, so any residual duplicate reads
//      None. The Endpoint arm has no extent guard: slot clear plus
//      report increment run unconditionally per candidate, exact
//      now that pre-collect dedupes (wave-26 LOW overcount closed).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave26_duplicate_candidates_no_double_pmm_free_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = destroy_window(&space);
    let precollect = window(&destroy, "let mut candidates:", "let mapped_frame =");
    assert!(precollect.contains("!candidates.contains(&(cap.cap_type, cap.object_ref))"), "pre-collect dedupes aliases (wave-31 proc30)");
    assert!(destroy.contains("Dedupe on the distinct"), "destroy dedupe documented at pre-collect (wave-31 proc30)");
    assert_eq!(
        count(destroy, "if space.object_referenced(cap_type, obj_id) {"),
        2,
        "both free loops gate on remaining references"
    );
    // Untyped arm: extent re-read, guarded free, slot cleared inside.
    let ut_extent = destroy.find("space\n            .untyped(obj_id)").unwrap_or_else(|| destroy.find(".untyped(obj_id)").expect("untyped extent read"));
    let ut_guard = destroy.find("if let Some((base, size_bits)) = extent {").expect("untyped extent guard");
    let ut_clear = destroy.find("space.untypeds[(obj_id - 1) as usize] = None;").expect("untyped clear");
    let ut_free = destroy.find("free(base, (size_bits - 12) as usize)").expect("untyped free");
    assert!(ut_extent < ut_guard && ut_guard < ut_clear && ut_clear < ut_free, "untyped free is extent-guarded (duplicate reads None)");
    // Frame arm: same shape through the frames table.
    let fr_extent = destroy.find(".get((obj_id - 1) as usize)").expect("frame extent read");
    let fr_guard = destroy.find("if let Some((phys, len)) = extent {").expect("frame extent guard");
    let fr_clear = destroy.find("space.frames[(obj_id - 1) as usize] = None;").expect("frame clear");
    let fr_free = destroy.find("free(phys, order)").expect("frame free");
    assert!(fr_extent < fr_guard && fr_guard < fr_clear && fr_clear < fr_free, "frame free is extent-guarded (duplicate reads None)");
    // Endpoint arm: unguarded clear plus count, exact post-dedupe.
    let ep = window(&destroy, "CapType::Endpoint => {", "CapType::Notification => {");
    assert!(ep.contains("space.endpoints[(obj_id - 1) as usize] = None;"), "endpoint arm clears the slot");
    assert!(ep.contains("report.endpoints += 1;"), "endpoint arm counts the clear");
    assert!(!ep.contains("if let"), "endpoint arm carries no extent guard (dedupe makes count exact)");
}

// ---------------------------------------------------------------------
// (2a) Queue provenance: release_unentered_claim_locked receives
//      the do_switch_inner q. All three sites pass the identical
//      (q, cpu) pair, and every do_switch_inner door supplies the
//      guard honestly: direct doors lock CORE_QUEUES[cpu] for the
//      same cpu variable they pass; the two-step doors (yield_now,
//      timer_tick) forward (q, cpu) unchanged through
//      reschedule_current_inner / timer_tick_inner. Census: five
//      do_switch calls (2 via reschedule, 3 direct). CoreQueue has
//      no cpu-owner field, so this pairing is a call-site
//      invariant; push_ready_checked_inner cannot detect a
//      mismatched queue, only a mismatched cpu argument.
// ---------------------------------------------------------------------

fn door_lock_before_call(door: &str, lock: &str, call: &str) {
    let lock_at = door.find(lock).unwrap_or_else(|| panic!("door lock {lock:?} missing"));
    let call_at = door.find(call).unwrap_or_else(|| panic!("door call {call:?} missing"));
    assert!(lock_at < call_at, "door must lock its queue before the switch call");
}

#[test]
fn lane8_wave26_locked_release_queue_provenance_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let do_switch = window(&sched, "fn do_switch_inner(", "pub fn timer_tick(");
    assert_eq!(
        count(&do_switch, "release_unentered_claim_locked(q, new_idx, cpu);"),
        3,
        "three locked sites, all with the do_switch_inner (q, cpu) pair"
    );
    assert_eq!(
        count(&do_switch, "release_unentered_claim(new_idx, cpu);"),
        0,
        "no unlocked release under the held queue lock"
    );
    let locked = window(&sched, "fn release_unentered_claim_locked(", "fn unclaim_to_ready(");
    assert!(locked.contains("push_ready_checked_inner(q, cpu, idx, identity);"), "locked variant pushes on the held q with the same cpu");
    assert!(!locked.contains("enqueue_ready_identity"), "locked variant never re-locks via enqueue");
    assert!(!locked.contains("CORE_QUEUES"), "locked variant never touches the queue array");
    assert_eq!(count(&sched, "do_switch_inner(q, cpu,"), 2, "two reschedule doors forward (q, cpu)");
    assert_eq!(count(&sched, "do_switch_inner(&mut q, cpu,"), 3, "three direct doors pass (&mut q, cpu)");
    // Two-step doors.
    let yield_now = window(&sched, "pub fn yield_now()", "pub fn block_current");
    door_lock_before_call(&yield_now, "CORE_QUEUES[cpu].lock()", "reschedule_current_inner(&mut q, cpu)");
    assert!(yield_now.contains("let cpu = crate::mm::tlb::current_cpu_index();"), "yield_now cpu is the current cpu");
    let timer_tick = window(&sched, "pub fn timer_tick(_tick: u64)", "pub fn yield_now()");
    door_lock_before_call(&timer_tick, "CORE_QUEUES[cpu].try_lock()", "timer_tick_inner(&mut q, cpu, elapsed)");
    let timer_inner = window(&sched, "fn timer_tick_inner(q:", "fn reschedule_current_inner(q:");
    assert_eq!(count(&timer_inner, "reschedule_current_inner(q, cpu)"), 2, "timer door forwards (q, cpu) twice");
    let resched = window(&sched, "fn reschedule_current_inner(q:", "fn do_switch_inner(");
    assert_eq!(count(&resched, "do_switch_inner(q, cpu, cur_idx, next_idx)"), 2, "reschedule forwards (q, cpu) to do_switch twice");
    // Direct doors.
    let block = window(&sched, "pub fn block_current(state: ThreadState)", "pub fn arm_ipc_timeout");
    door_lock_before_call(&block, "CORE_QUEUES[cpu].lock()", "do_switch_inner(&mut q, cpu, cur_idx, next_idx)");
    assert!(block.contains("let cpu = crate::mm::tlb::current_cpu_index();"), "block cpu is the current cpu");
    let suspend = window(&sched, "pub fn suspend_thread_identity(", "pub fn resume_thread(");
    door_lock_before_call(&suspend, "CORE_QUEUES[cpu].lock()", "do_switch_inner(&mut q, cpu, thread_idx, next_idx)");
    assert!(suspend.contains("entry.tcb.assigned_cpu as usize\n"), "suspend cpu snapshot is the assigned cpu");
    assert!(suspend.contains("if entry.tcb.assigned_cpu as usize != cpu"), "suspend revalidates assignment under the lock");
    let fastpath = window(&sched, "pub fn fastpath_switch", "pub fn ap_idle_loop");
    door_lock_before_call(&fastpath, "CORE_QUEUES[cpu].lock()", "do_switch_inner(&mut q, cpu, cur_idx, new_idx)");
    assert!(fastpath.contains("let cpu = crate::mm::tlb::current_cpu_index();"), "fastpath cpu is the current cpu");
    // CoreQueue carries no owner tag: pairing cannot be self-checked.
    let queue = window(&sched, "pub struct CoreQueue {", "impl CoreQueue {");
    assert!(queue.contains("pub fpu_owner"), "the only owner field is the FPU owner, not a cpu tag");
    assert!(!queue.contains("cpu:") && !queue.contains("cpu_id") && !queue.contains("core_id"), "CoreQueue has no cpu owner field");
}

// ---------------------------------------------------------------------
// (2b) Wrong-cpu refusal: push_ready_checked_inner validates the
//      identity twice, and each validation requires
//      assigned_cpu == cpu (the cpu argument), Ready, not dying,
//      and no active cpu, all before any linking into q.ready.
//      A thread assigned to a different cpu is refused (stale
//      event counted) and never linked. The shared unclaim guard
//      likewise requires active_on_cpu == cpu before Ready.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave26_push_ready_checked_refuses_wrong_cpu_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let push = window(&sched, "pub(crate) fn push_ready_checked_inner(", "pub(crate) fn enqueue_ready_identity");
    assert_eq!(count(&push, "entry.tcb.assigned_cpu as usize == cpu"), 2, "assigned-cpu check runs in both validations");
    assert_eq!(count(&push, "identity.matches(idx, entry.tcb.generation)"), 2, "identity check runs in both validations");
    assert_eq!(count(&push, "entry.tcb.state == ThreadState::Ready"), 2, "Ready check runs in both validations");
    assert_eq!(count(&push, "entry.tcb.active_on_cpu.is_none()"), 2, "inactive check runs in both validations");
    let first_at = push.find("entry.tcb.assigned_cpu as usize == cpu").expect("first assigned check");
    let remove_at = push.find("remove_from_ready_queues_inner(q, idx);").expect("queue dedup");
    let second_at = find_after(&push, first_at + 1, "entry.tcb.assigned_cpu as usize == cpu");
    let link_at = push.find("let queue = &mut q.ready[pri];").expect("link site");
    assert!(first_at < remove_at && remove_at < second_at && second_at < link_at, "both validations precede linking");
    assert!(push.contains("STALE_TCB_EVENTS.fetch_add(1, Ordering::Relaxed);"), "refusals count a stale event");
    let unclaim = window(&sched, "fn unclaim_to_ready(", "fn cancel_switch_out_locked(");
    assert!(unclaim.contains("entry.tcb.active_on_cpu != Some(cpu as u8)"), "unclaim requires active on this cpu");
    assert!(unclaim.contains("entry.tcb.state = ThreadState::Ready;"), "unclaim publishes Ready only for the guarded claim");
}

// ---------------------------------------------------------------------
// (2c) execute_switch unlocked site unchanged: exactly one
//      unlocked release in the file, inside the defensive cpu>=4
//      arm, reached with no CORE_QUEUES guard held (no queue lock
//      token before the call in the function prefix). The unlocked
//      variant requeues through enqueue_ready_identity(cpu, ...),
//      which locks CORE_QUEUES[cpu] itself.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave26_execute_switch_unlocked_site_unchanged_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    assert_eq!(
        count(&sched, "release_unentered_claim(new_idx, cpu);"),
        1,
        "unlocked release census stays one"
    );
    let exec = window(&sched, "fn execute_switch(pending: PendingSwitch)", "fn interrupts_enabled()");
    assert_eq!(count(&exec, "release_unentered_claim(new_idx, cpu);"), 1, "the site lives in execute_switch");
    assert_eq!(count(&exec, "release_unentered_claim_locked"), 0, "execute_switch never uses the locked variant");
    let call_at = exec.find("release_unentered_claim(new_idx, cpu);").expect("unlocked call");
    let prefix = &exec[..call_at];
    assert!(prefix.contains("let cpu = crate::mm::tlb::current_cpu_index();"), "execute_switch cpu is the current cpu");
    assert!(prefix.contains("if cpu >= 4"), "the site sits in the defensive cpu>=4 arm");
    assert!(!prefix.contains("CORE_QUEUES"), "no queue lock is held at the unlocked site");
    let unlocked = window(&sched, "fn release_unentered_claim(idx: usize, cpu: usize)", "fn release_unentered_claim_locked(");
    assert!(unlocked.contains("let _ = enqueue_ready_identity(cpu, idx, identity);"), "unlocked variant enqueues by cpu");
    assert!(!unlocked.contains("push_ready_checked_inner(q"), "unlocked variant takes no held queue");
    let enqueue = window(&sched, "pub(crate) fn enqueue_ready_identity", "/// Claim the next runnable");
    assert!(enqueue.contains("let mut q = CORE_QUEUES[cpu].lock();"), "enqueue locks CORE_QUEUES[cpu] for the caller");
}

// ---------------------------------------------------------------------
// (3) emit_display census: every production emit( site in
//     shell_filecmds.rs classified. Twelve sites: two inside the
//     sanitizer itself (gated byte or question mark), one verbatim
//     data site in run_cat, and nine message sites that emit only
//     literals or constant-returning usage helpers. All variable
//     message bytes (entry name, error cmd, error path,
//     conditional cmd) go through emit_display; no raw
//     emit(name), emit(cmd), or emit(path) remains. run_ls emits
//     only through write_ls_entry.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave26_emit_display_census_pin() {
    let fc = source_pins::read_anchor("init/src/shell_filecmds.rs");
    let prod = &fc[..fc.find("#[cfg(test)]").expect("test module gate")];
    let helper = window(prod, "fn emit_display(", "pub fn write_ls_entry");
    assert!(helper.contains("if (0x20..=0x7E).contains(&b) {"), "sanitizer gate is the printable range");
    assert_eq!(count(&helper, "emit(&[b]);"), 1, "printable bytes pass singly");
    assert_eq!(count(&helper, "emit(b\"?\");"), 1, "other bytes render as question mark");
    assert_eq!(count(prod, "emit("), 12, "production emit census is twelve sites");
    // Message writers: variable bytes sanitized, rest literal.
    assert_eq!(count(prod, "emit_display(emit, name);"), 1, "ls entry name sanitized");
    assert_eq!(count(prod, "emit_display(emit, cmd);"), 3, "error and conditional cmd sanitized (3 sites)");
    assert_eq!(count(prod, "emit_display(emit, path);"), 1, "error path sanitized");
    assert_eq!(count(prod, "emit_display(emit,"), 5, "five sanitized variable emissions total");
    for raw in ["emit(name);", "emit(cmd);", "emit(path);", "emit(entry"] {
        assert_eq!(count(prod, raw), 0, "no verbatim variable message emission: {raw}");
    }
    assert_eq!(count(prod, "emit(usage_cat());"), 2, "usage emit sites take the constant helper");
    assert_eq!(count(prod, "emit(usage_ls());"), 1, "ls usage emit site takes the constant helper");
    assert_eq!(count(prod, "emit(match err {"), 1, "reason emit takes match literals only");
    let err = window(prod, "pub fn write_error(", "pub fn run_ls");
    assert_eq!(count(&err, "emit_display(emit,"), 3, "write_error sanitizes cmd twice and path once");
    // Usage helpers return compile-time literals, not caller bytes.
    let usage_ls = window(prod, "pub fn usage_ls()", "pub fn usage_cat()");
    assert!(usage_ls.contains(r#"b"Usage: ls [path]\r\n""#), "usage_ls is a literal");
    let usage_cat = window(prod, "pub fn usage_cat()", "fn emit_display(");
    assert!(usage_cat.contains(r#"b"Usage: cat <path>\r\n""#), "usage_cat is a literal");
    // run_ls: no direct emit; entries route through write_ls_entry.
    let run_ls = window(prod, "pub fn run_ls<", "pub fn run_cat<");
    assert!(!run_ls.contains("emit("), "run_ls has no direct emit site");
    assert!(run_ls.contains("write_ls_entry(emit, entry.name_bytes(), entry.is_dir)"), "run_ls routes names through the sanitizing writer");
    // run_cat: the single sanctioned verbatim data site.
    let run_cat_start = prod.find("pub fn run_cat<").expect("run_cat anchor");
    let run_cat = &prod[run_cat_start..];
    assert_eq!(count(&run_cat, "emit(&buf[..n]);"), 1, "cat data emits verbatim");
    assert!(!run_cat.contains("emit_display"), "cat data never passes the sanitizer");
    assert!(prod.contains("stream chunks verbatim"), "cat verbatim intent stays documented");
}

// ---------------------------------------------------------------------
// (4) E820 independent recompute: parse the vmx writer literals
//     and the linux_boot ACPI constants out of source text,
//     evaluate the three entries, and cross-check counts, types,
//     sum, contiguity, and ACPI-in-reserved against compiled
//     constants. Matches the /tmp python recompute at this base.
// ---------------------------------------------------------------------

fn parse_int_after(src: &str, name: &str) -> u64 {
    let at = src.find(name).unwrap_or_else(|| panic!("const {name} missing"));
    let rest = &src[at..];
    let eq = rest.find('=').expect("const equals");
    let tail = rest[eq + 1..].trim_start();
    if let Some(hex) = tail.strip_prefix("0x") {
        let digits: String = hex.chars().take_while(|c| c.is_ascii_hexdigit() || *c == '_').collect();
        u64::from_str_radix(&digits.replace('_', ""), 16).expect("hex const parse")
    } else {
        let digits: String = tail.chars().take_while(|c| c.is_ascii_digit() || *c == '_').collect();
        digits.replace('_', "").parse::<u64>().expect("dec const parse")
    }
}

fn parse_plus_offset(src: &str, name: &str) -> u64 {
    let at = src.find(&format!("const {name}")).unwrap_or_else(|| panic!("const {name} missing"));
    let rest = &src[at..];
    let semi = rest.find(';').expect("const semicolon");
    let decl = &rest[..semi];
    let plus = decl.find('+').expect("plus offset");
    let digits: String = decl[plus + 1..].chars().skip_while(|c| c.is_whitespace()).take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u64>().expect("offset parse")
}

#[test]
fn lane8_wave26_e820_recompute_pin() {
    use crate::linux_boot::{
        LINUX_GUEST_BIOS_WINDOW_END, LINUX_GUEST_BIOS_WINDOW_START, LINUX_GUEST_DSDT_GPA,
        LINUX_GUEST_DSDT_LEN, LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN, LINUX_GUEST_FADT_GPA,
        LINUX_GUEST_FADT_LEN, LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN, LINUX_GUEST_RAM_END,
        LINUX_GUEST_RAM_SIZE, LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN, LINUX_GUEST_RSDT_GPA,
        LINUX_GUEST_RSDT_LEN, LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN,
    };
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let lb = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    // vmx literals.
    let ram = parse_int_after(&vmx, "LINUX_GUEST_RAM_MIB") * 1024 * 1024;
    assert_eq!(ram, LINUX_GUEST_RAM_SIZE, "vmx RAM recompute matches linux_boot");
    assert_eq!(LINUX_GUEST_RAM_END, LINUX_GUEST_RAM_SIZE, "RAM end equals RAM size");
    let bp_gpa = parse_int_after(&vmx, "LINUX_BOOT_PARAMS_GPA");
    assert_eq!(bp_gpa, 0x0009_0000, "boot params GPA literal");
    let entries_off = parse_int_after(&vmx, "BOOT_PARAMS_E820_ENTRIES_OFF");
    let table_off = parse_int_after(&vmx, "BOOT_PARAMS_E820_TABLE_OFF");
    let entry_size = parse_int_after(&vmx, "BOOT_PARAMS_E820_ENTRY_SIZE");
    assert_eq!((entries_off, table_off, entry_size), (0x01e8, 0x02d0, 20), "e820 encoding offsets");
    assert_eq!(table_off + 3 * entry_size, 0x030c, "three entries end at 0x30c");
    assert!(table_off + 3 * entry_size <= 4096, "table fits the params page");
    let t_ram = parse_int_after(&vmx, "E820_TYPE_RAM");
    let t_res = parse_int_after(&vmx, "E820_TYPE_RESERVED");
    assert_eq!((t_ram, t_res), (1, 2), "e820 type literals");
    let literal = window(&vmx, "let e820 = [", "page[BOOT_PARAMS_E820_ENTRIES_OFF] = e820.len() as u8;");
    assert_eq!(count(&literal, "E820_TYPE_"), 3, "literal carries three typed entries");
    assert_eq!(count(&literal, "0x0010_0000u64"), 3, "split literal used three times");
    assert!(literal.contains("LINUX_GUEST_RAM_SIZE - 0x0010_0000u64"), "third entry sized from RAM end");
    assert!(vmx.contains("page[BOOT_PARAMS_E820_ENTRIES_OFF] = e820.len() as u8;"), "count byte stores the literal length");
    assert!(vmx.contains("BOOT_PARAMS_E820_TABLE_OFF + index * BOOT_PARAMS_E820_ENTRY_SIZE"), "table stride uses the entry size");
    assert!(vmx.contains("write_u64(&mut page, off, *addr);") && vmx.contains("write_u64(&mut page, off + 8, *len);") && vmx.contains("write_u32(&mut page, off + 16, *kind);"), "entry fields at 0, 8, 16");
    // Recomputed entries.
    let split = 0x0010_0000u64;
    let entries: [(u64, u64, u64); 3] = [
        (0, bp_gpa, t_ram),
        (bp_gpa, split - bp_gpa, t_res),
        (split, ram - split, t_ram),
    ];
    assert_eq!(entries[0], (0, 0x9_0000, 1), "entry 0 recompute");
    assert_eq!(entries[1], (0x9_0000, 0x7_0000, 2), "entry 1 recompute");
    assert_eq!(entries[2], (0x10_0000, 0x7f0_0000, 1), "entry 2 recompute");
    let total: u64 = entries.iter().map(|e| e.1).sum();
    assert_eq!(total, ram, "entry lengths sum to guest RAM");
    assert_eq!(entries[0].0, 0, "first entry starts at zero");
    for w in entries.windows(2) {
        assert_eq!(w[1].0, w[0].0 + w[0].1, "entries contiguous, no gap or overlap");
    }
    assert_eq!(entries[2].0 + entries[2].1, ram, "last entry ends at RAM end");
    // ACPI chain recompute from linux_boot text offsets and lengths.
    let bios_lo = parse_int_after(&lb, "LINUX_GUEST_BIOS_WINDOW_START");
    let bios_hi = parse_int_after(&lb, "LINUX_GUEST_BIOS_WINDOW_END");
    assert_eq!((bios_lo, bios_hi), (LINUX_GUEST_BIOS_WINDOW_START, LINUX_GUEST_BIOS_WINDOW_END), "bios window cross-check");
    assert!(lb.contains("pub const LINUX_GUEST_RSDP_GPA: u64 = LINUX_GUEST_BIOS_WINDOW_START;"), "rsdp sits at the window start");
    let rsdp = bios_lo;
    let rsdt = rsdp + parse_plus_offset(&lb, "LINUX_GUEST_RSDT_GPA");
    let fadt = rsdt + parse_plus_offset(&lb, "LINUX_GUEST_FADT_GPA");
    let madt = fadt + parse_plus_offset(&lb, "LINUX_GUEST_MADT_GPA");
    let xsdt = madt + parse_plus_offset(&lb, "LINUX_GUEST_XSDT_GPA");
    let dsdt = xsdt + parse_plus_offset(&lb, "LINUX_GUEST_DSDT_GPA");
    let facs = dsdt + parse_plus_offset(&lb, "LINUX_GUEST_FACS_GPA");
    assert_eq!(
        (rsdp, rsdt, fadt, madt, xsdt, dsdt, facs),
        (LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDT_GPA, LINUX_GUEST_FADT_GPA, LINUX_GUEST_MADT_GPA, LINUX_GUEST_XSDT_GPA, LINUX_GUEST_DSDT_GPA, LINUX_GUEST_FACS_GPA),
        "ACPI GPA chain recompute matches compiled constants"
    );
    let lens = [
        parse_int_after(&lb, "LINUX_GUEST_RSDP_LEN"),
        parse_int_after(&lb, "LINUX_GUEST_RSDT_LEN"),
        parse_int_after(&lb, "LINUX_GUEST_FADT_LEN"),
        parse_int_after(&lb, "LINUX_GUEST_MADT_LEN"),
        parse_int_after(&lb, "LINUX_GUEST_XSDT_LEN"),
        parse_int_after(&lb, "LINUX_GUEST_DSDT_LEN"),
        parse_int_after(&lb, "LINUX_GUEST_FACS_LEN"),
    ];
    assert_eq!(
        lens,
        [LINUX_GUEST_RSDP_LEN as u64, LINUX_GUEST_RSDT_LEN as u64, LINUX_GUEST_FADT_LEN as u64, LINUX_GUEST_MADT_LEN as u64, LINUX_GUEST_XSDT_LEN as u64, LINUX_GUEST_DSDT_LEN as u64, LINUX_GUEST_FACS_LEN as u64],
        "ACPI length recompute matches compiled constants"
    );
    let chain = [(rsdp, lens[0]), (rsdt, lens[1]), (fadt, lens[2]), (madt, lens[3]), (xsdt, lens[4]), (dsdt, lens[5]), (facs, lens[6])];
    let (res_addr, res_len, res_type) = entries[1];
    assert_eq!(res_type, t_res, "middle entry is RESERVED");
    for (addr, len) in chain {
        assert!(addr >= res_addr && addr + len <= res_addr + res_len, "ACPI range {addr:#x} len {len:#x} inside reserved entry");
        for (a, l, t) in entries {
            if t == t_ram {
                assert!(addr + len <= a || addr >= a + l, "ACPI range {addr:#x} must not sit in usable RAM");
            }
        }
    }
    assert_eq!(facs + lens[6], 0x000E_022c, "ACPI chain ends at the FACS end");
    assert!(facs + lens[6] <= bios_hi && bios_hi == split, "chain ends inside the bios window and reserved entry");
}
