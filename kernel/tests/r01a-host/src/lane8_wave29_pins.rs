//! Lane 8 Wave-29 (fresh verification of integrated tip "dc9482e2b"):
//! adversarial pins for five items. (1) Saturating overlap ends:
//! fresh u128 exact-math mirror over a near-MAX grid that includes
//! start == MAX rows; divergence from exact math occurs only with
//! a start at MAX, counted exactly; production census is two
//! saturating ends at each destroy site and none elsewhere.
//! (2) Admission ordering in MockFsDriver open and create: slot
//! and checked-counter precompute precede the snapshot and every
//! fs mutation on every leg, by source order. (3) is_migrating
//! census: the three named refusal sites pinned by source order,
//! plus a whole-file census of assignment writes showing no
//! fourth unguarded setter (the self-migration refusal writes no
//! assignment; the non-Ready setter relies on its state recheck).
//! (4) s10 recorded_at: the new range regex checked against every
//! sealed ws4 sidecar (the 13 smp1+smp2 values, plus the 10 smp4
//! values in the same tree, 23 total) by a hand mirror of the
//! regex field ranges. (5) Dispatch spot recount: independent
//! state-first mirror for FuncReq over the four session states
//! and the Ready substate legs, refusal codes recounted.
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
    src.find(needle).unwrap_or_else(|| panic!("anchor {needle:?} must exist"))
}

// ---------------------------------------------------------------------
// (1) Saturating overlap ends. Mirror: exact math in u128 versus
//     the production saturating predicate over starts in
//     {0, 0x1000, MAX-0x200000, MAX-0x1000, MAX-1, MAX} crossed
//     with lens in {0, 1, 0x1000, 0x200000, 0x400000} (900 cells).
//     Conjunct divergence is exact: the phys conjunct diverges
//     iff phys == MAX and base+len exceeds MAX; the base conjunct
//     diverges iff base == MAX and phys+flen exceeds MAX. Overall
//     hits therefore agree whenever both starts sit below MAX,
//     and every overall divergence carries a start at MAX (76 on
//     this grid: 30 phys-only, 30 base-only, 16 both). A start at
//     MAX alone does not diverge: the other end must pass MAX
//     (end exactly at MAX, or a zero guarded end, still agrees).
//     The documented sole divergence (start exactly at MAX
//     against an end past MAX) is exactly this condition.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave29_saturating_overlap_max_start_pin() {
    let sat_hit = |phys: u64, flen: u64, base: u64, len: u64| {
        phys < base.saturating_add(len) && base < phys.saturating_add(flen)
    };
    let math_hit = |phys: u64, flen: u64, base: u64, len: u64| {
        (phys as u128) < (base as u128) + (len as u128)
            && (base as u128) < (phys as u128) + (flen as u128)
    };
    let max = u64::MAX;
    let max128 = max as u128;
    let starts: [u64; 6] = [0, 0x1000, max - 0x20_0000, max - 0x1000, max - 1, max];
    let lens: [u64; 5] = [0, 1, 0x1000, 0x20_0000, 0x40_0000];
    let (mut cells, mut below_max_div, mut phys_only, mut base_only, mut both) =
        (0u32, 0u32, 0u32, 0u32, 0u32);
    for &phys in &starts {
        for &flen in &lens {
            for &base in &starts {
                for &len in &lens {
                    cells += 1;
                    let a_sat = phys < base.saturating_add(len);
                    let a_math = (phys as u128) < (base as u128) + (len as u128);
                    let b_sat = base < phys.saturating_add(flen);
                    let b_math = (base as u128) < (phys as u128) + (flen as u128);
                    assert_eq!(
                        a_sat != a_math,
                        phys == max && (base as u128) + (len as u128) > max128,
                        "phys conjunct divergence exact (phys {phys:#x} base {base:#x} len {len:#x})"
                    );
                    assert_eq!(
                        b_sat != b_math,
                        base == max && (phys as u128) + (flen as u128) > max128,
                        "base conjunct divergence exact (phys {phys:#x} flen {flen:#x} base {base:#x})"
                    );
                    let sat = sat_hit(phys, flen, base, len);
                    let math = math_hit(phys, flen, base, len);
                    assert_eq!(sat, a_sat && b_sat, "sat mirror decomposition");
                    assert_eq!(math, a_math && b_math, "math mirror decomposition");
                    if phys < max && base < max {
                        if sat != math {
                            below_max_div += 1;
                        }
                        assert_eq!(sat, math, "below-MAX starts must agree (phys {phys:#x} flen {flen:#x} base {base:#x} len {len:#x})");
                    }
                    if sat != math {
                        assert!(
                            phys == max || base == max,
                            "divergence requires a start at MAX (phys {phys:#x} flen {flen:#x} base {base:#x} len {len:#x})"
                        );
                        match (phys == max, base == max) {
                            (true, true) => both += 1,
                            (true, false) => phys_only += 1,
                            (false, true) => base_only += 1,
                            (false, false) => unreachable!("divergence without MAX start"),
                        }
                    }
                }
            }
        }
    }
    assert_eq!(cells, 900, "grid cell census");
    assert_eq!(below_max_div, 0, "no divergence below MAX starts");
    assert_eq!((phys_only, base_only, both), (30, 30, 16), "divergence recount by MAX-start side");
    assert_eq!(phys_only + base_only + both, 76, "divergence total recount");

    // Named rows: each MAX-start shape diverges against a past-MAX
    // end; MAX starts against an end at or below MAX agree.
    for (phys, flen, base, len) in [
        (max, 0x1000u64, max - 0x1000, 0x20_0000u64),
        (max - 0x1000, 0x2000, max, 0x1000),
        (max, 0x1000, max, 0x1000),
    ] {
        assert!(math_hit(phys, flen, base, len), "named MAX row overlaps in exact math");
        assert!(!sat_hit(phys, flen, base, len), "named MAX row diverges under saturation");
    }
    for (phys, flen, base, len) in [
        (max, 0x1000u64, max - 0x1000, 0x1000u64),
        (max, 0x1000, 0, 0),
        (max - 1, 0x1000, max - 1, 0x2000),
    ] {
        assert_eq!(
            sat_hit(phys, flen, base, len),
            math_hit(phys, flen, base, len),
            "MAX-adjacent row without a past-MAX end must agree"
        );
    }

    // Production census: four saturating overlap ends (two per
    // site, each conjunct once, no plain-add end left at either
    // site, wave-29 proc28 note at both) plus, wave47, one
    // saturating kernel-image reserved end in
    // is_address_in_usable_ram: 5 whole-file.
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    assert_eq!(count(&space, "saturating_add"), 5, "whole-file saturating census (wave47: 4 overlap + 1 kernel-image end)");
    assert_eq!(
        count(&space, "info.kernel_phys_start.saturating_add(info.kernel_size)"),
        1,
        "kernel-image reserved end census (wave47)"
    );
    assert_eq!(count(&space, "wave-29 proc28"), 2, "proc28 note at both sites");
    for conjunct in [
        "phys.as_u64() < base.saturating_add(ulen)",
        "base < phys.as_u64().saturating_add(len)",
        "phys < base.saturating_add(len)",
        "base < phys.saturating_add(flen)",
    ] {
        assert_eq!(count(&space, conjunct), 1, "conjunct census: {conjunct}");
    }
    let covered = window(
        &space,
        "let covered = untyped_ranges",
        "space.frames[(obj_id - 1) as usize] = None;",
    );
    assert_eq!(count(&covered, "saturating_add"), 2, "covered-check saturates both ends");
    assert!(
        !covered.contains("phys.as_u64() < base + ulen")
            && !covered.contains("base < phys.as_u64() + len"),
        "covered-check carries no plain-add end"
    );
    let helper = window(
        &space,
        "fn untyped_has_mapped_frame(&self, untyped_id: u64) -> bool",
        "fn frame_has_live_mappings(&self, frame_id: u64) -> bool",
    );
    assert_eq!(count(&helper, "saturating_add"), 2, "helper saturates both ends");
    assert!(
        !helper.contains("phys < base + len") && !helper.contains("base < phys + flen"),
        "helper carries no plain-add end"
    );
}

// ---------------------------------------------------------------------
// (2) Admission ordering in MockFsDriver open and create. In both
//     bodies the admission block (zero-counter refusal, free-slot
//     position, checked counter precompute into next_handle_after)
//     precedes the flush snapshot, and the snapshot precedes every
//     fs mutation. Open legs: the exists selector read, truncate,
//     create-as-open create_file, and open_node all sit after the
//     snapshot; the handle install and the counter assignment (the
//     precomputed value) sit before flush-or-rollback. Create leg:
//     create_file sits after admission and snapshot. Any fs
//     mutation before admission would fail the pre-admission
//     segment census (no fs mutation needle may appear there).
// ---------------------------------------------------------------------

const FS_MUTATIONS: [&str; 8] = [
    "fs.truncate(",
    "fs.create_file(",
    "fs.open_node(",
    "fs.write_data(",
    "fs.create_dir(",
    "fs.unlink(",
    "fs.rmdir(",
    "fs.rename(",
];

#[test]
fn lane8_wave29_open_create_admission_order_pin() {
    let server = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");

    let open = window(
        &server,
        "    pub fn open(\n        &mut self,\n        path: &NormalizedPath,",
        "    pub fn close(&mut self, handle: DriverHandle",
    );
    let o_zero = idx(&open, "if self.next_handle == 0");
    let o_slot = idx(&open, ".position(|h| h.is_none())");
    let o_counter = idx(&open, ".checked_add(1)");
    let o_snap = idx(&open, "let snap = self.flush_snapshot(fs);");
    let o_exists = idx(&open, "fs.exists(path)");
    let o_truncate = idx(&open, "fs.truncate(id)?;");
    let o_create = idx(&open, "fs.create_file(path, mode");
    let o_open_node = idx(&open, "fs.open_node(node_id)?;");
    let o_assign = idx(&open, "self.next_handle = next_handle_after;");
    let o_install = idx(&open, "self.handles[idx] = Some(DriverHandleState {");
    let o_flush = idx(&open, "self.flush_or_rollback(fs, snap)?;");
    assert!(
        o_zero < o_slot && o_slot < o_counter && o_counter < o_snap,
        "open admission (zero, slot, checked counter) precedes snapshot"
    );
    assert!(
        o_snap < o_exists && o_exists < o_truncate && o_truncate < o_create,
        "open exists and truncate legs follow the snapshot"
    );
    assert!(
        o_create < o_open_node && o_open_node < o_assign && o_assign < o_install && o_install < o_flush,
        "open create-as-open leg, open count, precomputed counter, install, flush order"
    );
    assert_eq!(count(&open, "let snap = self.flush_snapshot(fs);"), 1, "open snapshots exactly once");
    assert_eq!(count(&open, "self.flush_or_rollback(fs, snap)"), 1, "open flushes exactly once");
    assert_eq!(count(&open, "next_handle_after"), 2, "open precompute and assignment only");
    assert_eq!(count(&open, "fs.truncate(id)?;"), 1, "open truncate leg exactly once");
    assert_eq!(count(&open, "fs.create_file(path, mode"), 1, "open create-as-open leg exactly once");
    assert_eq!(count(&open, "fs.open_node(node_id)?;"), 1, "open open-count leg exactly once");
    let open_pre = &open[..o_snap];
    for needle in FS_MUTATIONS {
        assert!(!open_pre.contains(needle), "open pre-admission segment carries no mutation {needle}");
    }
    assert!(
        open.contains("if !is_dir && flags.is_truncate() && flags.can_write()"),
        "open truncate leg stays write-gated"
    );

    let create = window(
        &server,
        "    pub fn create(\n        &mut self,\n        path: &NormalizedPath,",
        "    pub fn mkdir(",
    );
    let c_zero = idx(&create, "if self.next_handle == 0");
    let c_slot = idx(&create, ".position(|h| h.is_none())");
    let c_counter = idx(&create, ".checked_add(1)");
    let c_snap = idx(&create, "let snap = self.flush_snapshot(fs);");
    let c_create = idx(&create, "fs.create_file(path, mode");
    let c_assign = idx(&create, "self.next_handle = next_handle_after;");
    let c_install = idx(&create, "self.handles[idx] = Some(DriverHandleState {");
    let c_flush = idx(&create, "self.flush_or_rollback(fs, snap)?;");
    assert!(
        c_zero < c_slot && c_slot < c_counter && c_counter < c_snap,
        "create admission (zero, slot, checked counter) precedes snapshot"
    );
    assert!(
        c_snap < c_create && c_create < c_assign && c_assign < c_install && c_install < c_flush,
        "create file creation follows admission and snapshot; counter, install, flush order"
    );
    assert_eq!(count(&create, "let snap = self.flush_snapshot(fs);"), 1, "create snapshots exactly once");
    assert_eq!(count(&create, "self.flush_or_rollback(fs, snap)"), 1, "create flushes exactly once");
    assert_eq!(count(&create, "next_handle_after"), 2, "create precompute and assignment only");
    assert_eq!(count(&create, "fs.create_file(path, mode"), 1, "create creation leg exactly once");
    let create_pre = &create[..c_snap];
    for needle in FS_MUTATIONS {
        assert!(!create_pre.contains(needle), "create pre-admission segment carries no mutation {needle}");
    }
}

// ---------------------------------------------------------------------
// (3) is_migrating census. Three assignment-path refusal sites,
//     each pinned by source order: begin_remote_migration (Ready
//     requirement, then already-migrating refusal, then the sole
//     is_migrating = true), migrate_thread_core_identity
//     (already-migrating-or-dying refusal before its single begin
//     call, no assignment write), and the set_affinity Ready
//     recheck (is_migrating conjunct before its refusal, removal,
//     and mask write; the Ready arm writes no assignment). The
//     self-migration request is a fourth refusal that writes only
//     a pending target, never an assignment. Whole-file census:
//     six assigned_cpu writes (three fresh-TCB inits, the drain
//     accept gated on positive is_migrating, the Running handoff
//     consume gated on Running state, and the single non-Ready
//     set_affinity setter), one is_migrating = true, three
//     is_migrating = false. The non-Ready setter carries no
//     is_migrating conjunct: it rechecks the snapshot state
//     unchanged before writing, and migrating implies Ready by
//     the sole setter in begin, so the recheck excludes it.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave29_is_migrating_setter_census_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");

    let begin = window(
        &sched,
        "fn begin_remote_migration(",
        "fn rollback_remote_migration(",
    );
    assert!(
        idx(&begin, "entry.tcb.state != ThreadState::Ready")
            < idx(&begin, "if entry.tcb.is_migrating {")
            && idx(&begin, "if entry.tcb.is_migrating {")
                < idx(&begin, "\"thread is already migrating\"")
            && idx(&begin, "\"thread is already migrating\"")
                < idx(&begin, "entry.tcb.is_migrating = true;"),
        "begin refuse site: Ready, already-migrating refusal, sole set-true"
    );
    assert_eq!(count(&begin, "is_migrating = true"), 1, "begin holds the sole set-true");

    let migrate = window(
        &sched,
        "pub fn migrate_thread_core_identity(",
        "pub fn request_current_thread_migration(",
    );
    assert!(
        idx(&migrate, "if entry.tcb.is_migrating || entry.tcb.dying {")
            < idx(&migrate, "thread is already migrating or dying")
            && idx(&migrate, "thread is already migrating or dying")
                < idx(&migrate, "begin_remote_migration(thread_idx, source_cpu, target_cpu)?"),
        "migrate refuse site precedes its begin call"
    );
    assert_eq!(count(&migrate, "assigned_cpu = "), 0, "migrate writes no assignment");
    assert_eq!(count(&migrate, "is_migrating"), 1, "migrate refuse census");

    let affinity = window(
        &sched,
        "pub fn set_affinity_identity(",
        "pub fn migrate_thread_core(",
    );
    let ready_at = idx(&affinity, "if state == ThreadState::Ready {");
    let ready_end = idx(&affinity[ready_at..], "\n        } else {") + ready_at;
    let ready = &affinity[ready_at..ready_end];
    assert!(
        idx(&ready, "|| entry.tcb.is_migrating")
            < idx(&ready, "thread state changed during affinity migration")
            && idx(&ready, "thread state changed during affinity migration")
                < idx(&ready, "remove_from_ready_queues_inner(&mut q_current, thread_idx);"),
        "Ready recheck refuse site precedes removal"
    );
    assert!(
        idx(&ready, "|| entry.tcb.is_migrating")
            < idx(&ready, "entry.tcb.affinity_mask = affinity_mask;"),
        "Ready recheck precedes the mask write"
    );
    assert_eq!(count(&ready, "assigned_cpu = "), 0, "Ready arm writes no assignment directly");
    assert_eq!(count(&ready, "is_migrating"), 1, "Ready arm refuse census");
    assert_eq!(count(&affinity, "assigned_cpu = "), 1, "set_affinity family holds one assignment write");
    assert_eq!(count(&affinity, "assigned_cpu = valid_cpu as u8;"), 1, "the one write is the non-Ready setter");

    let non_ready = &affinity[idx(&affinity, "let Some(entry) = thread.as_mut() else")..];
    assert_eq!(count(non_ready, "is_migrating"), 1, "non-Ready slice carries only the sec30 mask-only conjunct (wave32)");
    assert!(
        idx(non_ready, "entry.tcb.state != state")
            < idx(non_ready, "entry.tcb.affinity_mask = affinity_mask;")
            && idx(non_ready, "entry.tcb.affinity_mask = affinity_mask;")
                < idx(non_ready, "entry.tcb.assigned_cpu = valid_cpu as u8;"),
        "non-Ready setter rechecks state before mask and assignment writes"
    );
    let conformant = &affinity[idx(&affinity, "let Some(ref mut entry) = *thread else")..];
    assert_eq!(count(conformant, "assigned_cpu = "), 0, "conformant setter writes no assignment");
    assert_eq!(count(conformant, "is_migrating"), 1, "conformant setter refuse census (sec30 mask-only conjunct)");

    let request = window(
        &sched,
        "pub fn request_current_thread_migration(",
        "pub fn configure_user_thread(",
    );
    assert!(
        idx(&request, "if entry.tcb.is_migrating || entry.tcb.pending_migration_target.is_some() {")
            < idx(&request, "thread already has a pending migration")
            && idx(&request, "thread already has a pending migration")
                < idx(&request, "entry.tcb.pending_migration_target = Some(target_cpu as u8);"),
        "self-migration refuse precedes the pending-target write"
    );
    assert_eq!(count(&request, "assigned_cpu = "), 0, "self-migration writes no assignment");

    assert_eq!(count(&sched, "assigned_cpu = "), 6, "whole-file assignment-write census");
    assert_eq!(count(&sched, "is_migrating = true"), 1, "whole-file set-true census");
    assert_eq!(count(&sched, "is_migrating = false"), 3, "whole-file set-false census");

    let drain = window(&sched, "fn drain_push_mailbox(", "fn remove_from_ready_queues_inner(");
    assert!(
        idx(&drain, "&& entry.tcb.is_migrating")
            < idx(&drain, "entry.tcb.assigned_cpu = cpu as u8;"),
        "drain accept requires positive is_migrating before the flip"
    );
    assert_eq!(count(&drain, "assigned_cpu = "), 1, "drain flip census");

    let handoff = window(
        &sched,
        "fn reschedule_current_inner(q: &mut CoreQueue, cpu: usize)",
        "fn do_switch_inner(",
    );
    assert!(
        idx(&handoff, "entry.tcb.state != ThreadState::Running")
            < idx(&handoff, "entry.tcb.assigned_cpu = cpu as u8;"),
        "handoff consume is Running-gated before its write"
    );
    assert_eq!(count(&handoff, "assigned_cpu = "), 1, "handoff write census");

    for (name, start, end) in [
        ("init_ap_idle", "pub fn init_ap_idle(cpu_id: usize) {", "pub fn init() {"),
        ("create_user_thread", "pub fn create_user_thread(", "pub fn create_managed_user_thread("),
        ("create_managed_user_thread", "pub fn create_managed_user_thread(", "pub fn with_tcb_mut"),
    ] {
        let init = window(&sched, start, end);
        assert_eq!(count(&init, "assigned_cpu = "), 1, "{name} fresh-TCB write census");
        assert_eq!(count(&init, "is_migrating"), 0, "{name} carries no migration state");
    }
}

// ---------------------------------------------------------------------
// (4) s10 recorded_at range check. The matrix grep now range-
//     checks month (01-12), day (01-31), hour (00-23), minute and
//     second (00-59) instead of digits only. Hand mirror of those
//     regex field ranges: fixed shape YYYY-MM-DDTHH:MM:SSZ with
//     every field in range. The mirror deliberately follows regex
//     semantics, not the calendar: day 31 passes in any month.
//     Every sealed sidecar in the tree is checked: smp1 (3) plus
//     smp2 (10) is the 13-value sealed set, and smp4 (10) in the
//     same matrix tree brings the census to 23, all matching.
// ---------------------------------------------------------------------

fn recorded_at_in_range(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' || b[19] != b'Z' {
        return false;
    }
    let digits = |lo: usize, hi: usize| -> Option<u32> {
        let mut v: u32 = 0;
        for &c in &b[lo..hi] {
            if !c.is_ascii_digit() {
                return None;
            }
            v = v * 10 + u32::from(c - b'0');
        }
        Some(v)
    };
    let (Some(_year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) = (
        digits(0, 4),
        digits(5, 7),
        digits(8, 10),
        digits(11, 13),
        digits(14, 16),
        digits(17, 19),
    ) else {
        return false;
    };
    (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && hour <= 23
        && minute <= 59
        && second <= 59
}

#[test]
fn lane8_wave29_s10_recorded_at_range_pin() {
    let matrix = source_pins::read_anchor("tools/s10_matrix.sh");
    let range_regex = "^ws4_recorded_at=[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])T([01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9]Z$";
    assert!(matrix.contains(range_regex), "range regex present in s10_matrix.sh");
    assert_eq!(count(&matrix, "grep -qE '^ws4_recorded_at="), 1, "single recorded_at check");
    assert!(
        !matrix.contains("^ws4_recorded_at=[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$"),
        "digits-only recorded_at regex retired"
    );
    let suite = source_pins::read_anchor("tools/test_s10_matrix.sh");
    assert!(suite.contains("2026-08-11T15:15:56Z"), "sealed-shape control value present");
    assert!(suite.contains("2026-13-45T99:99:99Z"), "out-of-range mutation present");

    // Mirror controls: boundaries pass, each out-of-range field
    // fails, shape drift fails, and February 31 passes exactly as
    // the regex allows it (range check, not calendar check).
    for good in ["2026-01-01T00:00:00Z", "2026-12-31T23:59:59Z", "2026-02-31T00:00:00Z"] {
        assert!(recorded_at_in_range(good), "mirror accepts {good}");
    }
    for bad in [
        "2026-13-45T99:99:99Z",
        "2026-00-10T00:00:00Z",
        "2026-12-00T00:00:00Z",
        "2026-12-32T00:00:00Z",
        "2026-12-31T24:00:00Z",
        "2026-12-31T23:60:00Z",
        "2026-12-31T23:59:60Z",
        "2026-08-11 15:15:56Z",
        "2026-8-11T15:15:56Z",
    ] {
        assert!(!recorded_at_in_range(bad), "mirror refuses {bad}");
    }

    let mut sealed13 = 0u32;
    let mut total = 0u32;
    for (smp, runs) in [("smp1", 3u32), ("smp2", 10), ("smp4", 10)] {
        for run in 1..=runs {
            let rel = format!("kernel/logs/ws4/matrix/{smp}/run{run:02}.cmd.txt");
            let sidecar = source_pins::read_anchor(&rel);
            assert_eq!(count(&sidecar, "ws4_recorded_at="), 1, "{rel} carries one recorded_at");
            let line = sidecar
                .lines()
                .find(|l| l.starts_with("ws4_recorded_at="))
                .expect("recorded_at line exists");
            let value = &line["ws4_recorded_at=".len()..];
            assert!(recorded_at_in_range(value), "{rel} value {value} matches the range regex mirror");
            total += 1;
            if smp != "smp4" {
                sealed13 += 1;
            }
        }
    }
    assert_eq!(sealed13, 13, "smp1 plus smp2 sealed census");
    assert_eq!(total, 23, "full matrix tree census (smp1, smp2, smp4)");
}

// ---------------------------------------------------------------------
// (5) Dispatch spot recount. Independent state-first mirror read
//     from the dispatch body: state is decided before the op kind
//     (AwaitingHello and AwaitingByeAck refuse BadState, Closed
//     refuses TerminalClosed, whatever the payload); inside Ready
//     the FuncReq precedence is attach-ack gate, then reserved
//     tag, then duplicate id, then table full. Four origins (the
//     four session states) crossed with FuncReq payloads, plus the
//     Ready substate legs (unacked, reserved, duplicate, full):
//     14 cells, 1 accepted, 13 refused (BadState 6, TerminalClosed
//     2, InvalidRequestId 2, DuplicateRequest 2, InflightFull 1;
//     refusal codes 5 twelve times and 10 once).
// ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Want {
    Accepted,
    BadState,
    TerminalClosed,
    InvalidId,
    Duplicate,
    Full,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    PreHello,
    ReadyState,
    AwaitingByeAckState,
    ClosedState,
}

fn mirror_funcreq(origin: Origin, acked: bool, outstanding: bool, full: bool, id: u32) -> Want {
    match origin {
        Origin::PreHello | Origin::AwaitingByeAckState => Want::BadState,
        Origin::ClosedState => Want::TerminalClosed,
        Origin::ReadyState => {
            if !acked {
                Want::BadState
            } else if id == 0 {
                Want::InvalidId
            } else if outstanding {
                Want::Duplicate
            } else if full {
                Want::Full
            } else {
                Want::Accepted
            }
        }
    }
}

#[test]
fn lane8_wave29_dispatch_funcreq_recount_pin() {
    use crate::vb_decide::{
        dispatch, VbDispatchError, VbDispatchEvent, VbDispatchOp, VbHello, VbSession,
        VbSessionState, VB_FUNC_OUTSTANDING_CAP,
    };
    use crate::vbridge_contract::{VB_ERR_BAD_STATE, VB_ERR_INFLIGHT_FULL, VB_TAG_NONE};
    assert_eq!(
        (VB_ERR_BAD_STATE, VB_ERR_INFLIGHT_FULL, VB_TAG_NONE, VB_FUNC_OUTSTANDING_CAP),
        (5, 10, 0, 8),
        "frozen refusal codes and table cap"
    );

    fn ready() -> VbSession {
        let mut session = VbSession::new();
        let _ = session.on_hello(VbHello::new(1, 1, 0));
        assert!(matches!(session.state(), VbSessionState::Ready { version: 1, features: 0 }));
        session
    }
    fn acked() -> VbSession {
        let mut session = ready();
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        assert!(session.ready_sub_state().attach_acknowledged);
        session
    }
    fn project(result: Result<VbDispatchEvent, VbDispatchError>) -> (Want, Option<u32>) {
        match result {
            Ok(VbDispatchEvent::Accepted { .. }) => (Want::Accepted, None),
            Ok(other) => panic!("unexpected accepted event kind: {other:?}"),
            Err(VbDispatchError::BadState { code }) => (Want::BadState, Some(code)),
            Err(VbDispatchError::TerminalClosed { code }) => (Want::TerminalClosed, Some(code)),
            Err(VbDispatchError::InvalidRequestId { code, .. }) => (Want::InvalidId, Some(code)),
            Err(VbDispatchError::DuplicateRequest { code, .. }) => (Want::Duplicate, Some(code)),
            Err(VbDispatchError::InflightFull { code, .. }) => (Want::Full, Some(code)),
            Err(other) => panic!("unexpected refusal variant: {other:?}"),
        }
    }

    let mut cells: Vec<(&str, VbSession, u32, Origin, bool, bool, bool)> = Vec::new();
    // Origin 1: AwaitingHello (fresh session), fresh and reserved ids.
    cells.push(("pre-hello id7", VbSession::new(), 7, Origin::PreHello, false, false, false));
    cells.push(("pre-hello id0", VbSession::new(), 0, Origin::PreHello, false, false, false));
    // Origin 2: Ready, unacknowledged (ack gate precedes reserved tag).
    cells.push(("ready-unacked id7", ready(), 7, Origin::ReadyState, false, false, false));
    cells.push(("ready-unacked id0", ready(), 0, Origin::ReadyState, false, false, false));
    // Ready acknowledged, empty table: fresh accepts, reserved refuses.
    cells.push(("ready-acked id7", acked(), 7, Origin::ReadyState, true, false, false));
    cells.push(("ready-acked id0", acked(), 0, Origin::ReadyState, true, false, false));
    // Ready acknowledged, id 7 outstanding: duplicate, and reserved wins over table state.
    let mut dup = acked();
    let first = dispatch(&mut dup, VbDispatchOp::FuncReq { request_id: 7 });
    assert!(matches!(first, Ok(VbDispatchEvent::Accepted { .. })), "seed FuncReq accepts");
    cells.push(("ready-acked dup id7", dup, 7, Origin::ReadyState, true, true, false));
    let mut dup0 = acked();
    let _ = dispatch(&mut dup0, VbDispatchOp::FuncReq { request_id: 7 });
    cells.push(("ready-acked dup id0", dup0, 0, Origin::ReadyState, true, false, false));
    // Ready acknowledged, table full (cap 8): fresh refuses full, duplicate wins over full.
    let mut full_fresh = acked();
    for id in 1..=8u32 {
        let r = dispatch(&mut full_fresh, VbDispatchOp::FuncReq { request_id: id });
        assert!(matches!(r, Ok(VbDispatchEvent::Accepted { .. })), "fill id {id} accepts");
    }
    cells.push(("ready-acked full id9", full_fresh, 9, Origin::ReadyState, true, false, true));
    let mut full_dup = acked();
    for id in 1..=8u32 {
        let _ = dispatch(&mut full_dup, VbDispatchOp::FuncReq { request_id: id });
    }
    cells.push(("ready-acked full dup id1", full_dup, 1, Origin::ReadyState, true, true, true));
    // Origin 3: AwaitingByeAck (Ready then Bye), fresh and reserved ids.
    let mut bye = ready();
    let _ = dispatch(&mut bye, VbDispatchOp::Bye);
    assert!(matches!(bye.state(), VbSessionState::AwaitingByeAck { .. }));
    cells.push(("awaiting-bye-ack id7", bye, 7, Origin::AwaitingByeAckState, false, false, false));
    let mut bye0 = ready();
    let _ = dispatch(&mut bye0, VbDispatchOp::Bye);
    cells.push(("awaiting-bye-ack id0", bye0, 0, Origin::AwaitingByeAckState, false, false, false));
    // Origin 4: Closed (Ready, Bye, ByeAck), fresh and reserved ids.
    let mut closed = ready();
    let _ = dispatch(&mut closed, VbDispatchOp::Bye);
    let _ = dispatch(&mut closed, VbDispatchOp::ByeAck);
    assert_eq!(closed.state(), VbSessionState::Closed);
    cells.push(("closed id7", closed, 7, Origin::ClosedState, false, false, false));
    let mut closed0 = ready();
    let _ = dispatch(&mut closed0, VbDispatchOp::Bye);
    let _ = dispatch(&mut closed0, VbDispatchOp::ByeAck);
    cells.push(("closed id0", closed0, 0, Origin::ClosedState, false, false, false));

    let (mut accepted, mut bad_state, mut terminal, mut invalid, mut duplicate, mut full) =
        (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
    let (mut code5, mut code10) = (0u32, 0u32);
    for (label, mut session, id, origin, ack, outstanding, is_full) in cells {
        let want = mirror_funcreq(origin, ack, outstanding, is_full, id);
        let before = session.state();
        let got = project(dispatch(&mut session, VbDispatchOp::FuncReq { request_id: id }));
        assert_eq!(got.0, want, "cell {label} mirror versus production");
        match want {
            Want::Accepted => {
                accepted += 1;
                assert_eq!(got.1, None, "cell {label} accepted carries no refusal code");
            }
            Want::BadState => {
                bad_state += 1;
                assert_eq!(got.1, Some(VB_ERR_BAD_STATE), "cell {label} code");
                code5 += 1;
                assert_eq!(session.state(), before, "cell {label} refusal leaves state unchanged");
            }
            Want::TerminalClosed => {
                terminal += 1;
                assert_eq!(got.1, Some(VB_ERR_BAD_STATE), "cell {label} code");
                code5 += 1;
                assert_eq!(session.state(), before, "cell {label} refusal leaves state unchanged");
            }
            Want::InvalidId => {
                invalid += 1;
                assert_eq!(got.1, Some(VB_ERR_BAD_STATE), "cell {label} code");
                code5 += 1;
                assert_eq!(session.state(), before, "cell {label} refusal leaves state unchanged");
            }
            Want::Duplicate => {
                duplicate += 1;
                assert_eq!(got.1, Some(VB_ERR_BAD_STATE), "cell {label} code");
                code5 += 1;
                assert_eq!(session.state(), before, "cell {label} refusal leaves state unchanged");
            }
            Want::Full => {
                full += 1;
                assert_eq!(got.1, Some(VB_ERR_INFLIGHT_FULL), "cell {label} code");
                code10 += 1;
                assert_eq!(session.state(), before, "cell {label} refusal leaves state unchanged");
            }
        }
    }
    assert_eq!(accepted + bad_state + terminal + invalid + duplicate + full, 14, "cell census");
    assert_eq!(accepted, 1, "recount: one accepted cell");
    assert_eq!(
        (bad_state, terminal, invalid, duplicate, full),
        (6, 2, 2, 2, 1),
        "recount: refusal variant breakdown"
    );
    assert_eq!((code5, code10), (12, 1), "recount: refusal code breakdown");
}
