//! Lane 8 Wave-27 (fresh verification of integrated tip "c45dcbd61"):
//! adversarial pins for four items. (1) Overlap predicate edges
//! (Lane 3 proc26): zero-length untyped range, frame adjacent at
//! exactly base+len, engulfing frame, and near-u64::MAX overflow
//! arithmetic, by mirror plus production source pins. Zero-length
//! is predicate-shape only (no reachable mint yields len 0) and
//! overflow wraps only at phys bases no mint can produce; both are
//! graded unreachable, recorded LOW latent. (2) set_affinity
//! recheck bypass (Lane 7 sec25): state away-and-back with a
//! concurrent assigned_cpu change passes the setter recheck; graded
//! benign because the mask+assignment pair is written atomically
//! under one lock hold by a caller-intended setter and the thread
//! is unqueued in that shape, so last-wins is a serial order.
//! (3) SVM absence recount (Lane 4 linuxboot26): independent counts
//! of the three needles in svm.rs, each zero, with vmx.rs positive
//! controls. (4) LINE_MAX (Lane 1 shell25): own behavioral fixture
//! feeding 128 printables plus one more, len and cursor pinned.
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

fn overlap_helper(space: &str) -> &str {
    window(
        space,
        "fn untyped_has_mapped_frame(&self, untyped_id: u64) -> bool",
        "fn frame_has_live_mappings(&self, frame_id: u64) -> bool",
    )
}

// ---------------------------------------------------------------------
// (1a) Overlap edge mirror. new_hit mirrors the production overlap
//      form exactly (plain adds; small values here, so no wrap).
//      Zero-length range: a frame at base is clear as required, a
//      frame straddling base is flagged (safe false positive against
//      the empty interval), disjoint frames stay clear. Adjacent at
//      exactly base+len clears; engulfing is detected.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave27_overlap_edge_mirror_pin() {
    let new_hit = |phys: u64, flen: u64, base: u64, len: u64, mapped: bool| {
        phys < base + len && base < phys + flen && mapped
    };
    let (base, len) = (0x10_0000u64, 0x10_0000u64);
    // Adjacent-after at exactly base+len: clear (proc26 preserved).
    assert!(!new_hit(base + len, 0x1000, base, len, true), "frame at exactly base+len must clear");
    assert!(new_hit(base + len - 0x1000, 0x1000, base, len, true), "last in-range page must hit");
    // Adjacent-before: clear.
    assert!(!new_hit(base - 0x1000, 0x1000, base, len, true), "frame ending exactly at base must clear");
    // Engulfing frame (starts before, ends after the range): detected.
    assert!(new_hit(base - 0x1000, len + 0x2000, base, len, true), "engulfing frame must be detected");
    assert!(new_hit(base - 0x800, len + 0x1000, base, len, true), "engulfing frame by half pages must be detected");
    // Exact fit and containment still detected; unmapped never fires.
    assert!(new_hit(base, len, base, len, true), "exact-fit frame must be detected");
    assert!(new_hit(base + 0x800, 0x1000, base, len, true), "contained frame must be detected");
    assert!(!new_hit(base - 0x1000, len + 0x2000, base, len, false), "unmapped engulfing frame must clear");
    // Zero-length untyped range (len 0), predicate-shape probe:
    // frame at base clears, as the task requires.
    assert!(!new_hit(base, 0x1000, base, 0, true), "zero-length range must clear a frame at base");
    assert!(!new_hit(base, 0, base, 0, true), "zero-length range and frame must clear");
    assert!(!new_hit(base + 0x1000, 0x1000, base, 0, true), "zero-length range must clear a frame above base");
    assert!(!new_hit(base - 0x1000, 0x1000, base, 0, true), "zero-length range must clear a frame ending at base");
    // The one zero-length shape the overlap form flags: a frame
    // straddling base. True interval overlap with an empty range is
    // false, so this is a false positive (destroy refused). Safe
    // direction only; never a missed mapping.
    assert!(new_hit(base - 0x800, 0x1000, base, 0, true), "zero-length straddler at base is flagged (safe false positive)");
    assert!(!new_hit(base - 0x800, 0x1000, base, 0, false), "unmapped zero-length straddler still clears");
}

// ---------------------------------------------------------------------
// (1b) Overflow arithmetic. wrap_hit models release-mode plain
//      addition with wrapping_add (host debug plain add would panic
//      instead). Each wrap side alone inverts a true hit into a
//      miss at bases near u64::MAX. Reachability: len derives from
//      1u64 << size_bits at the six create_root_cspace mints
//      (orders 10 and 10, literal 12, framebuffer power of two),
//      frame flen is forced 4 KiB, and bases are PMM allocations,
//      a boot region start, or the framebuffer address. None can
//      sit near u64::MAX, so the wrap is unreachable today; the
//      helper also recomputes len with a plain shift instead of
//      UntypedMemory::size checked_shl, so size_bits >= 64 would
//      panic in debug rather than yield len 0. Graded LOW latent at wave-27; hardened wave-29 proc28 (saturating ends), reachable verdicts unchanged.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave27_overlap_overflow_mirror_and_reachability_pin() {
    let wrap_hit = |phys: u64, flen: u64, base: u64, len: u64, mapped: bool| {
        phys < base.wrapping_add(len) && base < phys.wrapping_add(flen) && mapped
    };
    // base+len wraps: a frame at the true base is missed under wrap.
    let base = u64::MAX - 0xF_FFFF;
    assert!(base.wrapping_add(0x20_0000) < base, "mirror row must actually wrap base+len");
    assert!(!wrap_hit(base, 0x1000, base, 0x20_0000, true), "wrapped base+len misses a frame at base (mirror)");
    // phys+flen wraps while base+len lands exactly on MAX (no wrap):
    // a frame straddling the top inside the range is missed.
    let (b2, l2) = (u64::MAX - 0x10_0000, 0x10_0000u64);
    assert_eq!(b2.wrapping_add(l2), u64::MAX, "base+len must not wrap in this row");
    let phys2 = u64::MAX - 0x800;
    assert!(phys2.wrapping_add(0x1000) < phys2, "mirror row must actually wrap phys+flen");
    assert!(!wrap_hit(phys2, 0x1000, b2, l2, true), "wrapped phys+flen misses a top straddler (mirror)");
    // Non-wrapping neighbours of the same shapes still hit.
    assert!(wrap_hit(0x10_0000, 0x1000, 0x10_0000, 0x10_0000, true), "ordinary contained frame still hits under mirror");

    // Production binding (wave-29 flip): saturating adds at both ends,
    // len recomputed by plain shift (not UntypedMemory::size).
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let helper = overlap_helper(&space);
    assert!(helper.contains("phys < base.saturating_add(len)") && helper.contains("base < phys.saturating_add(flen)"), "production form is saturating overlap (wave-29 proc28)");
    assert!(helper.contains("1u64 << ut.size_bits()"), "range len recomputed by plain shift in helper");
    assert!(helper.contains("1u64 << frame.size_bits()"), "frame len recomputed by plain shift in helper");
    assert_eq!(count(&helper, "saturating_add"), 2, "helper saturates both overlap ends (wave-29 proc28)");
    assert!(!helper.contains("checked_add") && !helper.contains("wrapping_add"), "helper carries no other overflow guard");
    assert!(!helper.contains("phys < base + len"), "plain-add overlap form is gone");
    assert!(!helper.contains("ut.size()"), "helper does not call the checked-shl UntypedMemory::size");
    let untyped = source_pins::read_anchor("kernel/src/cap/untyped.rs");
    assert!(untyped.contains("1u64.checked_shl(self.size_bits as u32).unwrap_or(0)"), "size() is the checked-shl path the helper bypasses");
    // Reachable len census: orders 10/10 -> size_bits 22, reserved
    // and fallback literal 12, framebuffer power-of-two size_bits.
    assert!(space.contains("const BOOTSTRAP_UNTYPED_ORDER: usize = 10;"), "bootstrap order is 10 (4 MiB)");
    assert!(space.contains("const FRAME_UNTYPED_ORDER: usize = 10;"), "frame untyped order is 10 (4 MiB)");
    let root = window(&space, "fn create_root_cspace(", "fn retype_into_slot(");
    assert!(root.contains("(12 + BOOTSTRAP_UNTYPED_ORDER) as u8"), "bootstrap mint size_bits is 22");
    assert!(root.contains("(12 + FRAME_UNTYPED_ORDER) as u8"), "frame and agent mints size_bits is 22");
    assert_eq!(count(&root, "let size_bits = 12;"), 2, "reserved-region and fallback mints are literal 4 KiB");
    assert!(root.contains("size.next_power_of_two().trailing_zeros()"), "framebuffer mint rounds size up to a power of two");
    // Wave47 provenance split: 6 mints = 3 RAM `new` (bootstrap,
    // frame, agent-pool loop) + 3 device `new_device` (slot-20
    // reserved, slot-20 fallback, framebuffer), all in root.
    assert_eq!(count(&space, "UntypedMemory::new("), 3, "RAM untyped mints (wave47 provenance split)");
    assert_eq!(count(&space, "UntypedMemory::new_device("), 3, "device untyped mints (wave47 provenance split)");
    assert_eq!(count(&root, "UntypedMemory::new("), 3, "RAM mints inside create_root_cspace");
    assert_eq!(count(&root, "UntypedMemory::new_device("), 3, "device mints inside create_root_cspace");
    // Frame flen census: both frame kinds force size_bits 12.
    let validate = window(&space, "fn validate_retype_request(", "fn create_root_cspace(");
    assert!(validate.contains("Frame retype expects size_bits=12"), "Frame mint forced to 4 KiB");
    assert!(validate.contains("IoMem retype expects size_bits=12"), "IoMem mint forced to 4 KiB");
}

// ---------------------------------------------------------------------
// (2) set_affinity recheck bypass grade. The non-Ready setter
//     rechecks only snapshotted state equality and inactivity (plus
//     generation and dying), never assigned_cpu. So a thread that
//     went Suspended -> Ready -> Suspended (inactive again) while a
//     concurrent setter moved assigned_cpu still passes and writes
//     its own mask+assignment pair. Grade: benign, no harmful
//     interleaving demonstrated. The pair is written under one
//     THREADS lock hold with no re-lock between the writes, so the
//     surviving pair is always one caller's coherent request and
//     last-wins equals the serial order of the two setters at the
//     lock. In the away-and-back shape the thread is unqueued at
//     the write (suspend removes the Ready queue entry; resume
//     re-reads assigned_cpu fresh and enqueues through the checked
//     linker), so no lost wakeup follows. The harmful sec25 shape
//     (claimed/Running at the setter) still refuses via the active
//     and state rechecks. Mirror rows pin the decision; source
//     pins bind the window, the absent assigned recheck, the
//     atomic pair, and the resume/suspend queue facts.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave27_set_affinity_recheck_bypass_grade_pin() {
    // Mirror of the setter decision only (state equality + inactive).
    let refuses = |snap: &str, now: &str, active: bool| snap != now || active;
    assert!(!refuses("Suspended", "Suspended", false), "away-and-back to Suspended inactive passes (documented last-wins)");
    assert!(refuses("Suspended", "Ready", false), "now-Ready refuses");
    assert!(refuses("Suspended", "Running", true), "now-Running active refuses");
    assert!(refuses("Suspended", "Suspended", true), "active claim refuses even in same state");
    assert!(!refuses("BlockedOnSend", "BlockedOnSend", false), "unchanged blocked shape passes setter (branch guard refuses earlier)");

    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let affinity = window(&sched, "pub fn set_affinity_identity(", "pub fn migrate_thread_core(");
    // Setter window: last THREADS lock before the assignment write.
    let setter_at = affinity.find("entry.tcb.assigned_cpu = valid_cpu as u8;").expect("assignment setter");
    let lock_at = affinity[..setter_at].rfind("THREADS[thread_idx].lock()").expect("setter lock");
    let win = &affinity[lock_at..setter_at + "entry.tcb.assigned_cpu = valid_cpu as u8;".len()];
    assert!(win.contains("entry.tcb.state != state"), "setter rechecks snapshotted state");
    assert!(win.contains("entry.tcb.active_on_cpu.is_some()"), "setter rechecks inactivity");
    assert!(win.contains("entry.tcb.generation != generation || entry.tcb.dying"), "setter rechecks generation and dying");
    assert!(!win.contains("assigned_cpu as usize !="), "setter never rechecks assigned_cpu (the bypass under grade)");
    assert!(!win.contains("assigned_cpu as usize =="), "setter carries no assigned equality check either");
    // Atomic pair: both writes inside this one lock hold, mask
    // first, no second THREADS lock acquisition between them.
    let mask_at = win.find("entry.tcb.affinity_mask = affinity_mask;").expect("mask write in setter window");
    let assign_at = win.find("entry.tcb.assigned_cpu = valid_cpu as u8;").expect("assignment write");
    assert!(mask_at < assign_at, "mask write precedes assignment write in the same hold");
    assert_eq!(count(&win[mask_at..assign_at], "THREADS[thread_idx].lock()"), 0, "no re-lock between pair writes");
    let state_at = win.find("entry.tcb.state != state").expect("state recheck");
    assert!(state_at < mask_at, "recheck precedes both writes");
    // valid_cpu is drawn from the caller's own mask in this call.
    let valid_window = window(&affinity, "let mut valid_cpu = current_cpu;", "if state == ThreadState::Ready {");
    assert!(valid_window.contains("if (affinity_mask & (1 << i)) != 0"), "valid_cpu is the first set bit of the caller mask");
    assert!(valid_window.contains("valid_cpu = i;"), "valid_cpu assignment from caller mask bit");

    // Queue facts that make away-and-back benign: suspend of a
    // Ready thread removes its queue entry under the queue lock,
    // and resume re-reads assigned_cpu fresh in its retry loop,
    // revalidates it, and enqueues through the checked linker.
    let suspend = window(&sched, "pub fn suspend_thread_identity(", "pub fn resume_thread(");
    let ready_arm = window(&suspend, "ThreadState::Ready => {", "ThreadState::BlockedOnSend");
    assert!(ready_arm.contains("entry.tcb.state = ThreadState::Suspended;"), "suspend Ready arm publishes Suspended");
    assert!(ready_arm.contains("remove_from_ready_queues_inner(&mut q, thread_idx);"), "suspend Ready arm dequeues the thread");
    let resume = window(&sched, "pub fn resume_thread_identity(", "pub fn set_affinity(");
    assert!(resume.contains("entry.tcb.assigned_cpu as usize") && resume.contains("assigned_cpu as usize != cpu"), "resume re-reads and revalidates assigned_cpu in its loop");
    assert!(resume.contains("push_ready_checked_inner(&mut q, cpu, thread_idx, identity)"), "resume enqueues through the checked linker on the fresh cpu");
    assert!(resume.contains("entry.tcb.state = ThreadState::Ready;"), "resume publishes Ready only under its lock hold");
}

// ---------------------------------------------------------------------
// (3) SVM absence recount, independent of the Lane 4 pin. The three
//     needles occur zero times in svm.rs (comments included), while
//     vmx.rs carries each of them (positive controls, so the zero
//     is not vacuous). The SVM guest still reaches preparation only
//     through the shared backend entry point with LinuxPrep wrap.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave27_svm_absence_recount_pin() {
    let svm = source_pins::read_anchor("kernel/src/arch/x86_64/svm.rs");
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    for needle in ["LINUX_CMDLINE", "validate_linux_cmdline", "build_linux_guest_"] {
        assert_eq!(count(&svm, needle), 0, "svm.rs recount must stay zero: {needle}");
        assert!(count(&vmx, needle) > 0, "vmx.rs positive control must carry: {needle}");
    }
    assert!(vmx.contains("fn validate_linux_cmdline("), "vmx validator definition is the control");
    assert!(vmx.contains("build_linux_guest_rsdp"), "vmx ACPI builder family is the control");
    assert!(svm.contains("prepare_real_linux_guest_for_backend()"), "SVM guest reaches shared preparation");
    assert!(svm.contains(".map_err(SvmError::LinuxPrep)?"), "SVM guest wraps preparation errors verbatim");
    let guest_new = window(&svm, "impl SvmLinuxGuest {", "fn layout(&self)");
    assert_eq!(count(&guest_new, "prepare_real_linux_guest_for_backend()"), 1, "one shared preparation call in the guest constructor");
}

// ---------------------------------------------------------------------
// (4) LINE_MAX behavioral fixture, own pattern (letter cycle, not
//     the shell25 pattern). 128 printables through the guest wiring
//     (route_byte) land byte-exact with cursor at end; the 129th
//     and 130th printables are editor-owned no-ops: len stays 128,
//     cursor stays 128, line intact, invariant holds after each.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave27_line_max_128_plus_one_behavioral_pin() {
    use crate::init_shell_lineedit::{KeyEvent, KeyRoute, LINE_MAX, LineEditor};
    assert_eq!(LINE_MAX, 128, "LINE_MAX capacity is 128");
    let src = source_pins::read_anchor("init/src/shell_lineedit.rs");
    assert!(src.contains("pub const LINE_MAX: usize = 128;"), "production LINE_MAX literal is 128");

    let want: Vec<u8> = (0..128u32).map(|i| b'a' + (i % 26) as u8).collect();
    let mut ed = LineEditor::new();
    assert_eq!(ed.len(), 0);
    assert_eq!(ed.cursor(), 0);
    for (i, &b) in want.iter().enumerate() {
        match ed.route_byte(b) {
            KeyRoute::Editor(ev) => assert!(ev.line_changed, "byte {i} must insert under capacity"),
            other => panic!("byte {i} routed to {other:?}, want Editor"),
        }
        assert_eq!(ed.len(), i + 1, "len after byte {i}");
        assert_eq!(ed.cursor(), i + 1, "cursor after byte {i}");
        assert!(ed.check_invariant(), "invariant after byte {i}");
    }
    assert_eq!(ed.len(), 128, "len at capacity before over-capacity bytes");
    assert_eq!(ed.cursor(), 128, "cursor at capacity before over-capacity bytes");
    assert_eq!(ed.line(), want.as_slice(), "line byte-exact at capacity");
    // 129th and 130th printables: dropped cleanly, nothing moves.
    for b in [b'!', b'~'] {
        match ed.route_byte(b) {
            KeyRoute::Editor(ev) => assert_eq!(
                ev,
                KeyEvent { line_changed: false, submitted: false, aborted: false, clear_screen: false },
                "over-capacity byte {b} must be an editor-owned no-op"
            ),
            other => panic!("over-capacity byte routed to {other:?}, want Editor no-op"),
        }
        assert_eq!(ed.len(), 128, "len stays 128 after over-capacity byte");
        assert_eq!(ed.cursor(), 128, "cursor stays 128 after over-capacity byte");
        assert_eq!(ed.line(), want.as_slice(), "line intact after over-capacity byte");
        assert!(ed.check_invariant(), "invariant after over-capacity byte");
    }
    assert!(!want.contains(&b'!') && !want.contains(&b'~'), "fixture over-capacity bytes are absent from the line alphabet");
}
