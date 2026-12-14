//! Lane 8 Wave-28 (fresh verification of integrated tip "694fe2c95"):
//! adversarial pins for five items. (1) Rollback completeness of the
//! wave-28 MockFsDriver flush snapshot across open-truncate, write,
//! create, mkdir, unlink, rmdir, rename: source-pin the wiring per
//! op and grade escapes. The flush-refusal restore covers fs,
//! handles (offsets included, whole-array copy) and next_handle for
//! every op. The one reachable escape outside the flush trigger
//! (create() capacity check after create_file, graded LOW at
//! wave-28) is CLOSED by wave-29 vfs27: create and open both
//! precompute slot + checked counter before any mutation. The
//! mkdir/rename internal add_child fallback remains a LOW
//! latent-unreachable escape; the cfg(test)
//! write counter escapes by design (test-only field).
//! (2) Covered-check overlap (proc27) versus untyped_has_mapped_frame
//! (proc26): identical predicate form by source census.
//! (3) set_affinity missing-TCB (sec26): both direct setters refuse
//! before any write; the Ready migration path is unchanged.
//! (4) s10 fail-safe spot-check: source recount of the shell suite
//! (independent run recorded in the verify doc: 5 passed, 4 RED
//! scenarios plus 1 GREEN control).
//! (5) HELLO grid recount: fresh mirror over the negotiate logic
//! read from the vb_decide body, agreeing with production on all
//! 27 cells; accepted 12, refused 15.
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
// (1) Rollback completeness. Snapshot shape: exactly fs, handles,
//     next_handle, held in a Box so the no-backing path does not
//     reserve the tree. Restore copies all three in place. Driver
//     non-test fields are only handles, next_handle, block_backing;
//     block_backing is
//     correctly unsnapshotted because D1 flush validates the whole
//     filesystem before touching any sector (collection loop with
//     its four Unsupported returns precedes sectors.resize, and no
//     fallible call follows the resize). Per-op order pins prove
//     snapshot-before-mutation and flush_or_rollback-after-mutation.
//     Write updates the handle offset only after a successful
//     flush, so a refusal keeps the old offset twice over.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave28_rollback_flush_refusal_coverage_pin() {
    let server = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");

    // Snapshot shape. The value is a Box: a by-value Option<FlushSnapshot>
    // reserves the filesystem in the caller frame, and the prologue
    // probes that reservation before the no-backing return.
    let snap_struct = window(
        &server,
        "struct FlushSnapshot {",
        "impl fmt::Debug for MockFsDriver {",
    );
    assert!(snap_struct.contains("fs: InMemoryMockFs,"), "snapshot carries the filesystem");
    assert!(
        snap_struct.contains("handles: [Option<DriverHandleState>; VFS_MAX_DRIVER_HANDLES],"),
        "snapshot carries the whole handle array (offsets included)"
    );
    assert!(snap_struct.contains("next_handle: u64,"), "snapshot carries next_handle");
    assert!(!snap_struct.contains("block_backing"), "snapshot correctly omits block_backing");
    let snap_fn = window(
        &server,
        "fn flush_snapshot(&self, fs: &InMemoryMockFs) -> Option<alloc::boxed::Box<FlushSnapshot>> {",
        "fn flush_or_rollback(",
    );
    assert!(snap_fn.contains("if self.block_backing.is_none()"), "plain mock drivers snapshot nothing");
    assert!(
        snap_fn.contains("return Self::flush_snapshot_absent();"),
        "no-backing path does not build a snapshot"
    );
    let absent = window(
        &server,
        "fn flush_snapshot_absent() -> Option<alloc::boxed::Box<FlushSnapshot>> {",
        "fn alloc_flush_snapshot(",
    );
    let absent_body = &absent[..=absent.find('}').expect("absent body closes")];
    assert!(absent_body.contains("None"), "absent snapshot is a pointer-sized None");
    assert!(
        !absent_body.contains("InMemoryMockFs"),
        "absent path does not name the filesystem"
    );
    assert!(
        !absent_body.contains("copy_nonoverlapping"),
        "absent path does not copy a snapshot"
    );
    let alloc = window(
        &server,
        "fn alloc_flush_snapshot(&self, fs: &InMemoryMockFs) -> alloc::boxed::Box<FlushSnapshot> {",
        "fn flush_or_rollback(",
    );
    assert!(
        alloc.contains("Box::<FlushSnapshot>::new_uninit()"),
        "snapshot is allocated uninitialised on the heap"
    );
    let fs_copy = idx(
        &alloc,
        "core::ptr::copy_nonoverlapping(fs, core::ptr::addr_of_mut!((*dest).fs), 1);",
    );
    let handles_copy = idx(&alloc, "core::ptr::addr_of_mut!((*dest).handles),");
    let next_write = idx(
        &alloc,
        "core::ptr::addr_of_mut!((*dest).next_handle).write(self.next_handle);",
    );
    let init = idx(&alloc, "boxed.assume_init()");
    assert!(
        fs_copy < handles_copy && handles_copy < next_write && next_write < init,
        "heap fill writes fs, handles, and next_handle before assume_init"
    );
    assert!(!alloc.contains("fs.clone()"), "heap fill does not clone the filesystem onto the stack");
    assert!(
        !alloc.contains("Box::new(FlushSnapshot"),
        "heap fill does not build the snapshot by value"
    );
    let restore_fn = window(
        &server,
        "fn flush_or_rollback(",
        "/// Open a file or directory, returning a new",
    );
    assert!(
        restore_fn.contains("self.restore_flush_snapshot(fs, &snap);"),
        "refusal restores through the in-place helper"
    );
    assert!(restore_fn.contains("fs.copy_from(&snap.fs);"), "restore copies the filesystem in place");
    assert!(
        restore_fn.contains("self.handles.copy_from_slice(&snap.handles);"),
        "restore copies the whole handle array in place (offsets included)"
    );
    assert!(
        restore_fn.contains("self.next_handle = snap.next_handle;"),
        "restore writes next_handle"
    );
    assert!(!restore_fn.contains("*fs = snap.fs;"), "restore does not assign the filesystem by value");
    assert!(
        !restore_fn.contains("self.handles = snap.handles;"),
        "restore does not assign the handle array by value"
    );
    let mock = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    let copy_from = window(&mock, "fn copy_from(&mut self, source: &Self) {", "pub fn len(&self)");
    assert!(
        copy_from.contains("self.nodes.copy_from_slice(&source.nodes);"),
        "filesystem copy covers the node table"
    );
    assert!(
        copy_from.contains("self.data_slots.copy_from_slice(&source.data_slots);"),
        "filesystem copy covers the data pool"
    );
    assert_eq!(count(&server, "let snap = self.flush_snapshot(fs);"), 7, "seven ops snapshot (open, write, create, mkdir, unlink, rmdir, rename)");
    assert_eq!(count(&server, "self.flush_or_rollback(fs, snap)"), 7, "seven ops flush-or-rollback");

    // Driver field census: the only non-test fields are the snapshot
    // triple plus block_backing (pinned above as untouched on refusal).
    let driver_struct = window(
        &server,
        "pub struct MockFsDriver {",
        "#[derive(Clone, Copy, PartialEq, Debug)]\nenum HandleKind {",
    );
    assert_eq!(count(&driver_struct, "handles: [Option<DriverHandleState>;"), 1, "one handle array field");
    assert!(driver_struct.contains("next_handle: u64,"), "next_handle field present");
    assert_eq!(count(&driver_struct, "block_backing: Option<D1BlockDriver>,"), 1, "one block_backing field");
    assert!(driver_struct.contains("#[cfg(test)]"), "remaining fields are cfg(test) counters");

    // D1 flush validates before touching sectors, so an unsnapshotted
    // block_backing is untouched by any refusal in the flush path.
    let block = source_pins::read_anchor("crates/veridian-vfs-core/src/block_transport.rs");
    let flush = window(
        &block,
        "pub fn flush(&mut self, fs: &InMemoryMockFs) -> VfsResult<()> {",
        "#[cfg(test)]\nmod tests {",
    );
    assert_eq!(count(&flush, "return Err(VfsError::Unsupported);"), 4, "four validation refusals in the collection loop");
    let resize_at = idx(&flush, "sectors.resize(needed");
    let mut pos = 0usize;
    for _ in 0..4 {
        let at = find_after(&flush, pos, "return Err(VfsError::Unsupported);");
        assert!(at < resize_at, "every Unsupported refusal precedes the first sector write");
        pos = at + 1;
    }
    assert!(idx(&flush, "files.push((name.to_vec(), data));") < resize_at, "collection completes before resize");

    // Per-op wiring: snapshot before mutation, flush-or-rollback after.
    let open = window(&server, "pub fn open(", "pub fn close(");
    let admission_at = idx(&open, ".position(|h| h.is_none())");
    let snap_at = idx(&open, "let snap = self.flush_snapshot(fs);");
    assert!(admission_at < snap_at, "open capacity admission precedes snapshot and any mutation");
    assert!(open.contains("if self.next_handle == 0"), "open admission rejects a zero counter");
    assert!(open.contains("next_handle_after") && open.contains(".checked_add(1)"), "open admission precomputes the checked counter before mutation (wave-29 vfs27)");
    assert!(snap_at < idx(&open, "fs.truncate(id)?;"), "open snapshots before truncate");
    assert!(snap_at < idx(&open, "fs.create_file(path, mode"), "open snapshots before create-as-open");
    assert!(
        open.contains("if !is_dir && flags.is_truncate() && flags.can_write()"),
        "truncate leg is write-gated in open"
    );
    assert!(
        idx(&open, "self.handles[idx] = Some(DriverHandleState {") < idx(&open, "self.flush_or_rollback(fs, snap)?;"),
        "open installs the handle before flush-or-rollback"
    );
    assert_eq!(count(&open, "self.flush_or_rollback(fs, snap)"), 1, "open flushes exactly once");

    let write = window(&server, "pub fn write(", "pub fn seek(");
    assert!(idx(&write, "VfsError::BadHandle") < idx(&write, "let snap = self.flush_snapshot(fs);"), "write bad-handle refusal precedes snapshot");
    assert!(idx(&write, "let snap = self.flush_snapshot(fs);") < idx(&write, "fs.write_data(node_id"), "write snapshots before write_data");
    assert!(idx(&write, "fs.write_data(node_id") < idx(&write, "self.flush_or_rollback(fs, snap)?;"), "write flushes after write_data");
    assert!(
        idx(&write, "self.flush_or_rollback(fs, snap)?;") < idx(&write, "state.offset = offset.wrapping_add(n as i64);"),
        "write offset advances only after a successful flush (refusal keeps the old offset)"
    );
    assert!(
        idx(&write, "self.write_count.set(self.write_count.get() + 1);") < idx(&write, "let snap = self.flush_snapshot(fs);"),
        "cfg(test) write counter increments pre-snapshot (test-only escape, no production state)"
    );

    // create (wave-29 vfs27 flip): capacity + checked counter are
    // now precomputed before create_file, mirroring open, so a full
    // table refuses with no phantom file. The wave-28 LOW escape
    // (capacity check after create_file) is closed.
    let create = window(&server, "pub fn create(", "pub fn mkdir(");
    assert!(idx(&create, "let snap = self.flush_snapshot(fs);") < idx(&create, "fs.create_file(path, mode"), "create snapshots before create_file");
    assert!(idx(&create, "fs.create_file(path, mode") < idx(&create, "self.flush_or_rollback(fs, snap)?;"), "create flushes after handle install");
    assert!(
        idx(&create, ".position(|h| h.is_none())") < idx(&create, "fs.create_file(path, mode"),
        "create capacity admission precedes create_file (wave-29 vfs27)"
    );
    assert!(
        create.contains("next_handle_after") && create.contains(".checked_add(1)"),
        "create precomputes the checked counter before mutation (wave-29 vfs27)"
    );
    assert_eq!(count(&create, "self.flush_or_rollback(fs, snap)"), 1, "create flushes exactly once");

    // mkdir, unlink, rmdir, rename: single fs mutation between the
    // snapshot and the flush-or-rollback. Their internal fs ops
    // validate before mutating, and the post-insert add_child
    // fallback is unreachable after check_dir_has_room (LOW latent).
    for (name, start, end, fs_op) in [
        ("mkdir", "pub fn mkdir(", "pub fn unlink(", "fs.create_dir(path, mode"),
        ("unlink", "pub fn unlink(", "pub fn rmdir(", "fs.unlink(path)?;"),
        ("rmdir", "pub fn rmdir(", "pub fn rename(", "fs.rmdir(path)?;"),
        ("rename", "pub fn rename(", "// -- internal helpers", "fs.rename(old_path, new_path)?;"),
    ] {
        let op = window(&server, start, end);
        let s = idx(&op, "let snap = self.flush_snapshot(fs);");
        let m = idx(&op, fs_op);
        let f = idx(&op, "self.flush_or_rollback(fs, snap)");
        assert!(s < m && m < f, "{name}: snapshot, mutation, flush-or-rollback order");
        assert_eq!(count(&op, "self.flush_or_rollback(fs, snap)"), 1, "{name} flushes exactly once");
        assert_eq!(count(&op, "let snap = self.flush_snapshot(fs);"), 1, "{name} snapshots exactly once");
    }
}

// ---------------------------------------------------------------------
// (2) Covered-check overlap (proc27) versus untyped_has_mapped_frame
//     (proc26). Census over space.rs: each overlap conjunct occurs
//     exactly once in production form. After normalizing accessor
//     and variable names the covered conjuncts are byte-identical
//     to the helper conjuncts. The helper adds a mapped third
//     conjunct; the covered site has none (extent only). No strict
//     containment form survives at either site. Mirror rows show
//     the verdict change is confined to edge straddlers.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave28_covered_overlap_predicate_identity_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    assert_eq!(count(&space, "phys.as_u64() < base.saturating_add(ulen)"), 1, "proc28 covered first conjunct census (saturating)");
    assert_eq!(count(&space, "base < phys.as_u64().saturating_add(len)"), 1, "proc28 covered second conjunct census (saturating)");
    assert_eq!(count(&space, "phys < base.saturating_add(len)"), 1, "proc28 helper first conjunct census (saturating)");
    assert_eq!(count(&space, "base < phys.saturating_add(flen)"), 1, "proc28 helper second conjunct census (saturating)");

    let covered = window(
        &space,
        "let covered = untyped_ranges",
        "space.frames[(obj_id - 1) as usize] = None;",
    );
    assert!(!covered.contains(">= base"), "covered site carries no containment leg");
    assert!(!covered.contains("<= base + ulen"), "covered site carries no containment end");
    let covered_norm = covered
        .replace("phys.as_u64()", "phys")
        .replace("base.saturating_add(ulen)", "base.saturating_add(len)")
        .replace("phys.saturating_add(len)", "phys.saturating_add(flen)");
    assert!(covered_norm.contains("phys < base.saturating_add(len)"), "normalized covered first conjunct matches helper");
    assert!(covered_norm.contains("base < phys.saturating_add(flen)"), "normalized covered second conjunct matches helper");

    let helper = window(
        &space,
        "fn untyped_has_mapped_frame(&self, untyped_id: u64) -> bool",
        "fn frame_has_live_mappings(&self, frame_id: u64) -> bool",
    );
    assert!(helper.contains("phys < base.saturating_add(len)"), "helper first conjunct (saturating)");
    assert!(helper.contains("base < phys.saturating_add(flen)"), "helper second conjunct (saturating)");
    assert!(
        helper.contains("&& frame.mappings().iter().any(|slot| slot.is_some())"),
        "helper alone adds the mapped third conjunct"
    );
    assert!(!covered.contains("mappings()"), "covered site decides on extent alone");

    // Mirror: overlap versus the old strict-containment form. The
    // only changed verdicts are straddlers; contained, exact-fit,
    // disjoint and adjacent verdicts are unchanged.
    let overlap = |phys: u64, flen: u64, base: u64, len: u64| phys < base + len && base < phys + flen;
    let contained_old = |phys: u64, flen: u64, base: u64, len: u64| phys >= base && phys + flen <= base + len;
    let (base, len) = (0x10_0000u64, 0x10_0000u64);
    for (phys, flen, want) in [
        (base, 0x1000u64, true),
        (base + len - 0x1000, 0x1000, true),
        (base + len, 0x1000, false),
        (base - 0x1000, 0x1000, false),
        (base - 0x1000, len + 0x2000, true),
        (base + len - 0x800, 0x1000, true),
    ] {
        assert_eq!(overlap(phys, flen, base, len), want, "overlap mirror row phys {phys:#x}");
    }
    assert!(contained_old(base, 0x1000, base, len), "old form contained a contained frame");
    assert!(!contained_old(base - 0x1000, len + 0x2000, base, len), "old form missed the engulfing straddler");
    assert!(overlap(base - 0x1000, len + 0x2000, base, len), "new form covers the engulfing straddler");
    assert!(!contained_old(base + len - 0x800, 0x1000, base, len), "old form missed the right-edge straddler");
    assert!(overlap(base + len - 0x800, 0x1000, base, len), "new form covers the right-edge straddler");
}

// ---------------------------------------------------------------------
// (3) set_affinity missing-TCB (sec26). Both direct setters (the
//     non-Ready mask+assignment setter and the conformant mask-only
//     setter) now refuse with stale-identity before any write when
//     the TCB slot is empty at setter lock time. Source order per
//     setter: let-else lock unwrap, refusal, generation recheck,
//     writes. The Ready migration path keeps its identity read via
//     ok_or and its if-let mask writes; it carries neither let-else
//     form and no stale-identity refusal (unchanged by sec26).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave28_set_affinity_missing_tcb_refusal_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let identity = window(
        &sched,
        "pub fn set_affinity_identity(",
        "pub fn migrate_thread_core(",
    );
    assert!(
        identity.contains(".ok_or(\"thread not found\")?"),
        "snapshot block still refuses a missing TCB up front"
    );

    // Non-Ready direct setter: refusal precedes both writes.
    let nr_start = idx(&identity, "let Some(entry) = thread.as_mut() else");
    let nr_tail = &identity[nr_start..];
    let nr_refusal = idx(nr_tail, "return Err(\"stale thread identity\");");
    let nr_gen = idx(nr_tail, "entry.tcb.generation != generation || entry.tcb.dying");
    let nr_mask = idx(nr_tail, "entry.tcb.affinity_mask = affinity_mask;");
    let nr_assign = idx(nr_tail, "entry.tcb.assigned_cpu = valid_cpu as u8;");
    assert!(nr_refusal < nr_gen && nr_gen < nr_mask && nr_mask < nr_assign, "non-Ready setter: refuse, recheck, mask write, assignment write");
    let running_at = idx(&identity, "cannot migrate a running thread through affinity");
    assert!(running_at < nr_start, "running refusal precedes the non-Ready setter lock");

    // Conformant direct setter (current CPU already in mask):
    // refusal precedes the mask write; no assignment write exists.
    let conf_start = idx(&identity, "let Some(ref mut entry) = *thread else");
    let conf_tail = &identity[conf_start..];
    let conf_refusal = idx(conf_tail, "return Err(\"stale thread identity\");");
    let conf_gen = idx(conf_tail, "entry.tcb.generation != generation");
    let conf_mask = idx(conf_tail, "entry.tcb.affinity_mask = affinity_mask;");
    assert!(conf_refusal < conf_gen && conf_gen < conf_mask, "conformant setter: refuse, recheck, mask write");
    assert!(!conf_tail.contains("assigned_cpu = valid_cpu"), "conformant setter writes no assignment (cpu already valid)");

    // Census: the snapshot generation recheck, the two setter
    // refusals, and their two generation rechecks make five.
    assert_eq!(count(&identity, "\"stale thread identity\""), 5, "snapshot recheck plus two refusals plus two generation rechecks");

    // Ready path condition: identity read via ok_or, three if-let
    // mask writes (apply plus two rollbacks), no let-else setter
    // form and no stale-identity refusal inside the Ready arm.
    let ready_at = idx(&identity, "if state == ThreadState::Ready {");
    let ready_end = idx(&identity[ready_at..], "\n        } else {") + ready_at;
    let ready = &identity[ready_at..ready_end];
    assert!(ready.contains(".ok_or(\"thread not found\")?"), "Ready arm reads identity with ok_or refusal");
    assert_eq!(
        count(ready, "if let Some(ref mut entry) = *THREADS[thread_idx].lock()"),
        3,
        "Ready arm keeps three if-let mask writes (apply and two rollbacks)"
    );
    assert!(!ready.contains("let Some(entry) = thread.as_mut() else"), "Ready arm has no non-Ready let-else form");
    assert!(!ready.contains("let Some(ref mut entry) = *thread else"), "Ready arm has no conformant let-else form");
    assert!(!ready.contains("stale thread identity"), "Ready arm unchanged by sec26 (no stale refusal)");
}

// ---------------------------------------------------------------------
// (4) s10 fail-safe recount (wave-29 flip: suite now 26 checks).
//     Five original scenarios (four RED-expected, one GREEN 23/23
//     control) plus a sealed-shape GREEN control and 20 expect_red
//     mutations (per-key domains + missing keys) via one helper:
//     seven ok sites and seven bad sites. Source census here; the
//     independent run (26 passed, 0 failed) is in the wave-28 doc
//     addendum / wave-29 lane evidence.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave28_s10_red_recount_pin() {
    let suite = source_pins::read_anchor("tools/test_s10_matrix.sh");
    assert_eq!(count(&suite, "ok \""), 7, "seven ok verdict sites (5 original scenarios + sealed-shape control + expect_red helper)");
    assert_eq!(count(&suite, "bad \""), 7, "seven bad verdict sites");
    for scenario in ["finred", "nows4", "badaccel", "baditer", "allgood", "sealedgood"] {
        assert_eq!(count(&suite, &format!("run_scenario {scenario}")), 1, "scenario {scenario} runs exactly once");
    }
    assert_eq!(count(&suite, "RED at smp1"), 5, "RED grep sites (helper plus four explicit scenario checks)");
    assert!(suite.contains("matrix-total-green=23/23"), "GREEN control expects 23/23");
    assert!(suite.contains("s10 matrix self-tests: $pass passed, $fail failed"), "summary line present");
    for knob in ["STUB_FINALIZE_RC=1", "STUB_WS4_MODE=none", "STUB_WS4_MODE=badaccel", "STUB_ITER1=1", "STUB_WS4_DROP=", "2026-13-45T99:99:99Z"] {
        assert!(suite.contains(knob), "RED knob present: {knob}");
    }

    let matrix = source_pins::read_anchor("tools/s10_matrix.sh");
    assert_eq!(count(&matrix, "WRC=$?"), 2, "wrapper verdict captured on both run and finalize legs");
    let fin_at = idx(&matrix, "tools/phase2_boot_run.sh finalize");
    assert!(fin_at < find_after(&matrix, fin_at, "WRC=$?"), "finalize leg captures its verdict instead of discarding it");
    assert!(matrix.contains("RED at smp$S $NN (rc=$WRC)"), "stop-on-red abort line present");
    assert!(matrix.contains("grep -q '^iter1_exit_status=124$'"), "iter1 124 invariant checked per run");
    assert!(matrix.contains("matrix-total-green=$TOTAL/23"), "matrix total line present");
}

// ---------------------------------------------------------------------
// (5) HELLO grid recount. Fresh mirror of negotiate_version_in plus
//     negotiate_features read from the vb_decide body: inverted
//     first, our-inverted second, peer-below third, peer-above
//     fourth, else greatest common version and masked features.
//     Over (peer_min, peer_max, offered) in {0,1,2} cubed the mirror
//     agrees with production negotiate_hello on every cell and
//     counts 12 accepted and 15 refused (below 3, inverted 9,
//     above 3; accepting windows (0,1), (0,2), (1,1), (1,2)).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave28_hello_grid_recount_pin() {
    use crate::vb_decide::{negotiate_hello, VbHelloNegotiated, VbVersionError};
    use crate::vbridge_contract::{VB_FEATURES_V1, VB_VERSION_MAX, VB_VERSION_MIN};
    assert_eq!((VB_VERSION_MIN, VB_VERSION_MAX, VB_FEATURES_V1), (1, 1, 0), "frozen window and empty v1 mask");

    let mirror = |peer_min: u16, peer_max: u16, offered: u32| -> Result<VbHelloNegotiated, VbVersionError> {
        if peer_min > peer_max {
            return Err(VbVersionError::InvertedWindow);
        }
        if VB_VERSION_MIN > VB_VERSION_MAX {
            return Err(VbVersionError::NoOverlap);
        }
        if peer_max < VB_VERSION_MIN {
            return Err(VbVersionError::PeerBelowMin);
        }
        if peer_min > VB_VERSION_MAX {
            return Err(VbVersionError::PeerAboveMax);
        }
        let hi = if peer_max < VB_VERSION_MAX { peer_max } else { VB_VERSION_MAX };
        Ok(VbHelloNegotiated { version: hi, features: offered & VB_FEATURES_V1 })
    };

    let (mut accepted, mut below, mut inverted, mut above, mut no_overlap) = (0u32, 0u32, 0u32, 0u32, 0u32);
    let mut accepting_windows: Vec<(u16, u16)> = Vec::new();
    for peer_min in [0u16, 1, 2] {
        for peer_max in [0u16, 1, 2] {
            for offered in [0u32, 1, 2] {
                let want = mirror(peer_min, peer_max, offered);
                let got = negotiate_hello(peer_min, peer_max, offered);
                assert_eq!(got, want, "cell ({peer_min}, {peer_max}, {offered}) mirror versus production");
                match want {
                    Ok(n) => {
                        accepted += 1;
                        assert_eq!(n, VbHelloNegotiated { version: 1, features: 0 }, "accepted cell grants 1 and 0");
                        if offered == 0 {
                            accepting_windows.push((peer_min, peer_max));
                        }
                    }
                    Err(VbVersionError::PeerBelowMin) => below += 1,
                    Err(VbVersionError::InvertedWindow) => inverted += 1,
                    Err(VbVersionError::PeerAboveMax) => above += 1,
                    Err(VbVersionError::NoOverlap) => no_overlap += 1,
                }
            }
        }
    }
    assert_eq!(accepted, 12, "recount: 12 accepted cells");
    assert_eq!(below + inverted + above + no_overlap, 15, "recount: 15 refused cells");
    assert_eq!((below, inverted, above, no_overlap), (3, 9, 3, 0), "refusal breakdown below, inverted, above, none");
    assert_eq!(accepting_windows, vec![(0, 1), (0, 2), (1, 1), (1, 2)], "accepting windows recount");

    // Session layer spot rows: one accepted offer enters Ready
    // carrying the grant; one refused offer closes with the
    // unsupported-version code and no grant.
    use crate::vb_decide::{VbHello, VbSession, VbSessionEvent, VbSessionState};
    let mut session = VbSession::new();
    let granted = VbHelloNegotiated { version: 1, features: 0 };
    assert_eq!(
        session.on_hello(VbHello::new(1, 1, u32::MAX)),
        VbSessionEvent::HelloAccepted(granted),
        "session accepts (1, 1, u32max) granting 1 and 0"
    );
    assert_eq!(
        session.state(),
        VbSessionState::Ready { version: 1, features: 0 },
        "session enters Ready carrying the grant"
    );
    let mut refused = VbSession::new();
    assert_eq!(
        refused.on_hello(VbHello::new(2, 2, 0)),
        VbSessionEvent::HelloRefused { error: VbVersionError::PeerAboveMax, code: 2 },
        "session refuses (2, 2, 0) above-max with code 2"
    );
    assert_eq!(refused.state(), VbSessionState::Closed, "refused session is Closed");
}
