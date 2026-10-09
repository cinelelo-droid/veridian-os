//! Lane `rev-w25-corr-vu`: the hostile RE-VERIFICATION of
//! the corr-w25-fix-vspace-ucv heals (PR #715, merge
//! `3e776e238`, heal commit `4453a0a89`) at the merged tip
//! `b4e44487a3c27cdbd51427ccf5f2e8adf642142a` on
//! `wave1-integration` (dash -- the remote also carries
//! `wave1/integration` slash at `1f5e79d42` without the
//! merges; the PR base stays the slash branch). The corr
//! lane claimed four closures against the
//! rev-w25-fix-vspace-ucv findings plus one pre-healed
//! integrator item:
//!
//!   F-VU-REV-1 (m): binder rescan inside destroy_vspace's
//!     CAP -> PAGE_TABLE_EDIT_LOCK hold (vmm.rs:2528-2535)
//!     rescans THREADS[0..MAX] via with_tcb_mut asserting
//!     `vspace_root == root && vspace_generation ==
//!     generation && !tcb.dying`, Err'ing pre-tombstone.
//!   F-VU-REV-2 (m): TRACK-U conflict markers -- verified
//!     pre-healed integrator-side (zero marker lines).
//!   F-VU-REV-3 (m): table_at_mut doc (vmm.rs:602-631) now
//!     states the per-class contract: process-tree writers
//!     under PAGE_TABLE_EDIT_LOCK, kernel-PML4 writers as
//!     `VMM.lock()` callers of the *_no_flush twins, and a
//!     disjoint-trees/single-serializer invariant.
//!   F-VU-REV-4 (n): create_new_vspace's three
//!     `.expect("...Direct map overflow")` sites became
//!     checked_add -> rollback -> None (raw PMM free for
//!     the unregistered root at :1830-1841; reclaim walk
//!     for the kernel-PML4 arm at :1855-1863).
//!   F-VU-REV-5 (n): usercopy_redirect_target re-loads
//!     recover (Acquire) after the bounds pair and
//!     `continue`s on mismatch (interrupts.rs:389-391).
//!   Integrator heal (b4e44487a): the rev pin file's
//!     END-decl assert re-aimed to `successor_admits`.
//!
//! Review doc docs/tracku/reviews/w25-corr-vu.md; sidecar
//! kernel/logs/solo-integration/rev-w25-corr-vu.cmd.txt;
//! evidence kernel/logs/rev-w25-corr-vu/.
//!
//! Re-derivations (all verified independently on the merged
//! tree, none trusted):
//!   REV-1 SOUND. Both halves of the race serialize on
//!   CAP_SPACE: the bind's mark -> THREADS commit -> unmark
//!   all run inside SYS_TCB_CONFIGURE's single CAP hold
//!   (mod.rs:3380 mark, :3417 configure_user_thread commit,
//!   :3428 unmark on both arms); destroy's pending-consult
//!   (:2496), rescan (:2528) and tombstone (:2538) all run
//!   inside its own CAP -> EDIT hold. If bind's hold is
//!   entirely first, the commit is done and the rescan sees
//!   the slot (gen-exact, !dying); if destroy's hold is
//!   entirely first, the bind door's own registration-state
//!   consult inside ITS CAP hold sees the tombstone and
//!   refuses before mark. The rescan covers all
//!   MAX_THREADS slots under each slot lock (root+gen are
//!   written under the same slot lock, so the pair is
//!   atomic to the rescan); `!dying` is required so a
//!   pending-exit self-reap does not dead-refuse (the dying
//!   incumbent's stale root is inert -- it is never
//!   scheduled again). The Err is a real pre-tombstone
//!   refusal (F-VMM-5 contract: Err only pre-tombstone;
//!   door logs "VSpace retained" mod.rs:2596). Lock order:
//!   the new edge CAP -> EDIT -> THREADS[i] is leaf-legal --
//!   CAP -> THREADS[i] was already established (IPC-buffer
//!   gate + SYS_TCB_CREATE bind_result); every audited
//!   inverse is either try_lock-only (syscall fastpath,
//!   arch/x86_64/syscall.rs:514+:548 under the current-
//!   thread hold -- cannot form a wait cycle) or a
//!   documented one-way nest (THREADS -> PENDING_EXIT
//!   commit at scheduler.rs:5406; index-ordered two-slot in
//!   do_switch_inner). Retry is real: the reaper keeps the
//!   record and the next sweep re-drives; the door retries
//!   on the next delete.
//!   REV-2 SOUND: zero conflict-marker lines in
//!   TRACK-U-NATIVE-USERLAND.md at the merged tip.
//!   REV-3 heal VERIFIED, residual enumeration gap below.
//!   REV-4 heal VERIFIED, residual transitive panic below.
//!   REV-5 heal VERIFIED, residual ABA tear below.
//!   No NEW defect in the heal hunks: the rescan is the
//!   only new lock edge (leaf-legal), no new panic-capable
//!   op, no weakened check; the let-else arms free exactly
//!   the committed frames (raw PMM free before the zero
//!   write; reclaim walk after, on a zeroed root).
//!
//! Findings: F-CVU-REV-1..3 -- 0C/0M/0m/3n.
//!   F-1 (n) REV-3 residual: the doc's kernel-PML4 writer
//!     class ("VMM.lock() callers of the *_no_flush twins")
//!     is still under-enumerated -- `map_mmio_region`
//!     (vmm.rs:262) and `rollback_mmio_installs` (:330)
//!     reach the RAW workers `map_page_install`/
//!     `rollback_install` under `VMM.lock()` (:241/:329),
//!     never a twin; ecam.rs:332/:344 IS a twin caller but
//!     unlisted in the site enumeration; the vmm self-test
//!     (:1986-2057) writes the kernel tree under VMM.lock()
//!     likewise unlisted. The serialization invariant
//!     (VMM.lock() serializes kernel-table writers; disjoint
//!     trees) holds at every site -- doc-grade residual.
//!   F-2 (n) REV-4 residual: the door-path panic walk is
//!     not transitive-clean -- `alloc_zeroed_table`
//!     (vmm.rs:1791) still `.expect("Direct map overflow
//!     while zeroing page table")` and is reachable from
//!     SYS_VSPACE_CREATE via create_new_vspace's telemetry
//!     `map_page` -> `map_page_install` ->
//!     `alloc_table_journaled`. Same "unreachable with real
//!     PMM phys" caveat; the corr doc's "no user-
//!     triggerable panic remains" is falsified one level
//!     deeper.
//!   F-3 (n) REV-5 residual: the confirm stabilizes only
//!     `usercopy_recover_rip`; the bounds pair can still
//!     tear to (0, E) under a same-function disarm+rearm
//!     ABA (identical republished triple): reader sees
//!     recover=R, then start=0 (the disarm's clear or the
//!     idle gap before rearm), then end=E, then confirm=R
//!     -- the phantom window [0,E) admits any kernel rip <
//!     E for a wrong redirect (kernel-mode faults only;
//!     both consults gate `frame.cs & 3 != 3`,
//!     interrupts.rs:478/:555). Closure needs a triple
//!     compare or a seq/epoch cell.
//!
//! Green pins assert the verified-clean invariants; the
//! three `defect_*` pins are expected-RED and assert the
//! FIXED state. 11 green + 3 expected-red = 14 tests.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_corr_vu.rs";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const SYS_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const INT_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const ARCH_SYS_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const ECAM_RS: &str = "kernel/src/pci/ecam.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_vspace_ucv.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-corr-vu.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-corr-vu.cmd.txt";

    /// The corr merge + heal commit under verification.
    const HEAL: &str = "4453a0a897324f920fb5d7024f0b7111a8bd6747";
    const CORR_MERGE: &str = "3e776e238";
    /// The merged tip this re-verification was cut at.
    const MERGED_TIP: &str = "b4e44487a3c27cdbd51427ccf5f2e8adf642142a";

    /// Occurrences of `needle` in `hay`.
    fn find(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Slice `src` from the `from` needle to the `to` needle.
    fn span<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
        let a = pos(src, from);
        assert!(a != usize::MAX, "anchor missing: {from}");
        let b = src[a + 1..]
            .find(to)
            .map(|i| a + 1 + i)
            .unwrap_or(src.len());
        &src[a..b]
    }

    /// Run git inside the repo root; `want_status` returns
    /// the exit-code boolean instead of stdout.
    fn git_out(args: &[&str]) -> (bool, String) {
        let root = anchor_path("kernel");
        let repo = root.parent().unwrap().to_path_buf();
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(repo)
            .output()
            .expect("git invocation");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }
    fn git_ok(args: &[&str]) -> bool {
        git_out(args).0
    }

    // ----- green pins: verified-sound heals -----

    /// Merge identity: heal `4453a0a89`, corr merge
    /// `3e776e238` and the merged tip `b4e44487a` are all
    /// ancestors of HEAD at this review's authored tip; the
    /// reviewed commits are real objects.
    #[test]
    fn merged_tip_and_heal_identity() {
        for sha in [HEAL, CORR_MERGE, MERGED_TIP] {
            assert!(
                git_ok(&["merge-base", "--is-ancestor", sha, "HEAD"]),
                "{sha} not an ancestor of HEAD"
            );
        }
        // The heal touched exactly the granted kernel files.
        let names = git_out(&[
            "diff",
            "--name-only",
            &format!("{HEAL}^"),
            HEAL,
            "--",
            "kernel/src/",
        ])
        .1;
        let mut files: Vec<&str> = names.lines().filter(|l| !l.is_empty()).collect();
        files.sort_unstable();
        assert_eq!(
            files,
            vec![
                "kernel/src/arch/x86_64/interrupts.rs",
                "kernel/src/mm/vmm.rs",
                "kernel/src/syscall/mod.rs"
            ],
            "heal touched unexpected kernel files"
        );
    }

    /// F-VU-REV-1 heal shape: the rescan covers every slot
    /// [0..MAX_THREADS) via with_tcb_mut, asserts the
    /// gen-exact + !dying triple, and returns a real Err.
    #[test]
    fn rev1_rescan_shape() {
        let vmm = read_anchor(VMM_RS);
        let rescan = span(&vmm, "let still_bound", "tombstone FIRST");
        assert!(rescan.contains("0..crate::sched::scheduler::MAX_THREADS"));
        assert!(rescan.contains("with_tcb_mut(idx,"));
        assert!(rescan.contains("vspace_root == root"));
        assert!(rescan.contains("vspace_generation == generation"));
        assert!(rescan.contains("!tcb.dying"));
        assert!(rescan.contains("vspace still has live binders"));
        // The refusal is a real error return inside
        // destroy_vspace, pre-tombstone.
        let destroy = span(&vmm, "fn destroy_vspace", "tombstone FIRST");
        assert!(pos(destroy, "vspace still has live binders") != usize::MAX);
    }

    /// F-VU-REV-1 ordering: the rescan runs inside
    /// destroy_vspace's CAP -> EDIT hold, after the pending
    /// consult and BEFORE the tombstone commit; the door
    /// propagates the refusal as a retained vspace, not a
    /// silent skip.
    #[test]
    fn rev1_refusal_pre_tombstone_and_real() {
        let vmm = read_anchor(VMM_RS);
        let destroy = span(&vmm, "fn destroy_vspace", "\n}\n");
        let cap = pos(destroy, "CAP_SPACE.lock()");
        let edit = pos(destroy, "PAGE_TABLE_EDIT_LOCK.lock()");
        let consult = pos(destroy, "vspace bind in flight");
        let rescan = pos(destroy, "let still_bound");
        let tombstone = pos(destroy, "tombstone FIRST");
        assert!(
            cap < edit && edit < consult && consult < rescan && rescan < tombstone,
            "rescan not inside CAP->EDIT pre-tombstone"
        );
        let door = read_anchor(SYS_MOD_RS);
        assert!(door.contains("retained ({})"));
    }

    /// F-VU-REV-1 lock-graph: every THREADS -> CAP / THREADS
    /// -> EDIT inverse audited is try_lock-only or a
    /// documented one-way nest -- no blocking inverse exists
    /// to close a cycle against the new CAP -> EDIT ->
    /// THREADS[i] leaf edge.
    #[test]
    fn rev1_lock_edge_acyclic() {
        let arch = read_anchor(ARCH_SYS_RS);
        // The syscall fastpath holds current_thread_lock
        // (THREADS) and takes CAP_SPACE/THREADS[i] by
        // try_lock only -- cannot form a wait cycle.
        let fast = span(&arch, "current_thread_lock", "BlockedOnReceive");
        assert_eq!(
            find(fast, "try_lock()"),
            2,
            "fastpath not try_lock-only under the THREADS hold"
        );
        assert_eq!(
            find(fast, "CAP_SPACE.lock()"),
            0,
            "blocking CAP take under a THREADS hold"
        );
        let sched = read_anchor(SCHED_RS);
        // configure_user_thread drops the slot before its
        // CAP take (no THREADS -> CAP inverse).
        let cfg = span(&sched, "fn configure_user_thread", "pub fn start_thread");
        assert!(
            pos(cfg, "drop(thread)") < pos(cfg, "CAP_SPACE.lock()"),
            "configure takes CAP while holding THREADS[i]"
        );
    }

    /// F-VU-REV-3 heal: table_at_mut's doc now names the
    /// per-class contract (EDIT family for process trees,
    /// VMM.lock() callers of the *_no_flush twins for the
    /// kernel PML4) and the disjointness invariant. The
    /// class mechanism itself is real: ecam.rs reaches the
    /// twins under VMM.lock() + PAGE_TABLE_EDIT_LOCK.
    #[test]
    fn rev3_doc_classes_stated() {
        let vmm = read_anchor(VMM_RS);
        let doc = span(&vmm, "the WRITER variant", "unsafe fn table_at_mut");
        assert!(doc.contains("VMM.lock() callers of the *_no_flush"));
        assert!(doc.contains("PAGE_TABLE_EDIT_LOCK"));
        assert!(doc.contains("disjoint"));
        assert!(doc.contains("amd_vi.rs") || doc.contains("intel_vtd.rs"));
        let ecam = read_anchor(ECAM_RS);
        let e = span(&ecam, "fn map_ecam_page", "\n}\n");
        assert!(e.contains("VMM.lock()") && e.contains("map_page_no_flush"));
    }

    /// F-VU-REV-4 heal: create_new_vspace's own span carries
    /// zero panic ops; both checked_add arms roll back
    /// correctly -- raw PMM free for the not-yet-a-tree
    /// root (before the zero write), the reclaim walk for
    /// the kernel-PML4 arm (after, on a zeroed root) --
    /// then `return None`.
    #[test]
    fn rev4_door_span_clean_and_rolls_back() {
        let vmm = read_anchor(VMM_RS);
        let create = span(&vmm, "pub fn create_new_vspace", "\n}\n");
        assert_eq!(find(create, ".expect("), 0, "expect residue");
        assert_eq!(find(create, ".unwrap()"), 0, "unwrap residue");
        let arm_raw = pos(create, "PMM.lock().free(new_pml4_phys, 0)");
        let zero = pos(create, "write_bytes");
        let arm_reclaim = pos(create, "reclaim_unregistered_vspace(new_pml4_phys)");
        let none_ret = pos(create, "return None");
        assert!(arm_raw != usize::MAX && arm_raw < zero);
        assert!(arm_reclaim != usize::MAX && zero < arm_reclaim);
        assert!(none_ret != usize::MAX);
    }

    /// F-VU-REV-5 heal: the reader re-loads recover
    /// (Acquire) after the bounds pair and `continue`s on
    /// mismatch; the confirm is a second Acquire load on the
    /// same cell -- ordered, unelidable; the 4-slot loop is
    /// bounded.
    #[test]
    fn rev5_confirm_acquire_ordering() {
        let intr = read_anchor(INT_RS);
        let red = span(&intr, "fn usercopy_redirect_target", "\n}\n");
        let rec1 = pos(red, "usercopy_recover_rip.load(Ordering::Acquire)");
        let start = pos(red, "usercopy_start_rip.load(Ordering::Acquire)");
        let end = pos(red, "usercopy_end_rip.load(Ordering::Acquire)");
        let rec2 = pos(
            &red[rec1 + 1..],
            "usercopy_recover_rip.load(Ordering::Acquire)",
        )
        .saturating_add(rec1 + 1);
        assert!(rec1 != usize::MAX && rec1 < start && start < end && end < rec2);
        assert!(red.contains("!= recover_rip") && red.contains("continue"));
    }

    /// F-VU-REV-2 verified pre-healed integrator-side: zero
    /// live conflict-marker lines in the tracker.
    #[test]
    fn rev2_tracker_markers_gone() {
        let tracker = read_anchor(TRACKER);
        for marker in ["<<<<<<<", "=======", ">>>>>>>", "|||||||"] {
            assert_eq!(
                tracker.lines().filter(|l| l.starts_with(marker)).count(),
                0,
                "live '{marker}' marker line in TRACK-U"
            );
        }
    }

    /// Integrator heal honesty (b4e44487a): the rev pin
    /// file's END-decl assert now accepts
    /// `successor_admits(last_mod)` -- and the admit table
    /// genuinely carries the corr lane's decl + row, so the
    /// re-aim admits a REAL successor, not an open set.
    #[test]
    fn integrator_reaim_honest() {
        let rev = read_anchor(REV_PIN);
        assert!(rev.contains("crate::successor_admits(last_mod)"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_corr_w25_fix_vspace_ucv\""));
        assert!(lib.contains("\"| corr-w25-fix-vspace-ucv |\""));
        let last_mod = lib.trim_end().lines().last().unwrap_or("").trim();
        assert!(
            last_mod == "pub mod r_corr_w25_fix_vspace_ucv;" || crate::successor_admits(last_mod),
            "END decl missing"
        );
    }

    /// The prior lane's five defect_* pins assert REAL state
    /// (concrete mechanism needles / counts), not vacuous
    /// presence checks -- each is non-trivial.
    #[test]
    fn defect_pins_assert_real_state() {
        let rev = read_anchor(REV_PIN);
        let d1 = span(&rev, "defect_m_vu_rev1", "defect_m_vu_rev2");
        assert!(d1.contains("with_tcb_mut(") || d1.contains("vspace_root =="));
        let d2 = span(&rev, "defect_m_vu_rev2", "defect_m_vu_rev3");
        assert!(d2.contains("<<<<<<<"));
        let d3 = span(&rev, "defect_m_vu_rev3", "defect_n_vu_rev4");
        assert!(d3.contains("PAGE_TABLE_EDIT_LOCK") || d3.contains("VMM.lock()"));
        let d4 = span(&rev, "defect_n_vu_rev4", "defect_n_vu_rev5");
        assert!(d4.contains(".expect("));
        let d5 = span(&rev, "defect_n_vu_rev5", "\n}");
        assert!(d5.contains("usercopy_recover_rip.load(Ordering::Acquire)"));
    }

    /// Lane bookkeeping: review doc + tracker row + lib.rs
    /// admits + .gitignore negations + sidecar all exist;
    /// own file is US-ASCII.
    #[test]
    fn review_bookkeeping_and_ascii() {
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.is_ascii(), "review doc not US-ASCII");
        assert!(doc.contains("VERDICT:") && doc.contains("REVISE"));
        for id in ["F-CVU-REV-1", "F-CVU-REV-2", "F-CVU-REV-3"] {
            assert!(doc.contains(id), "doc missing {id}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-corr-vu-rev |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_corr_vu\""), "MODS admit missing");
        let last_mod = lib.trim_end().lines().last().unwrap_or("").trim();
        assert!(
            last_mod == "pub mod r_rev_w25_corr_vu;" || crate::successor_admits(last_mod),
            "END decl missing"
        );
        assert!(lib.contains("| w25-corr-vu-rev |"), "ROWS admit missing");
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/rev-w25-corr-vu/**/*.log"));
        assert!(gi.contains("!kernel/logs/rev-w25-corr-vu/**/*.txt"));
        assert!(gi.contains("!kernel/logs/solo-integration/rev-w25-corr-vu.cmd.txt"));
        assert!(anchor_path(SIDECAR).exists());
        let me = read_anchor(SELF_RS);
        assert!(me.is_ascii(), "pin module not US-ASCII");
    }

    // ----- expected-RED defect pins (assert the FIXED state) -----

    /// F-CVU-REV-1 (n): F-VU-REV-3 residual -- the doc's
    /// kernel-PML4 writer class is still under-enumerated:
    /// map_mmio_region (vmm.rs:262) / rollback_mmio_installs
    /// (:330) reach the RAW map_page_install/rollback_install
    /// workers under VMM.lock() -- never a *_no_flush twin --
    /// and ecam.rs:332/:344 is a fourth twin-caller site the
    /// enumeration omits. Serialization holds at every site
    /// (VMM.lock() is the kernel-tree serializer; disjoint
    /// trees stand) -- the claim is still false as a stated
    /// class.
    /// FIXED: the doc's kernel-PML4 class names the raw-
    /// worker callers too (map_mmio_region / rollback), OR
    /// the site list enumerates ecam.rs honestly, OR the
    /// class statement drops the universal ("writers are")
    /// for a mechanism-only claim.
    #[test]
    fn defect_n_cvu_rev1_writer_class_incomplete() {
        let vmm = read_anchor(VMM_RS);
        let doc = span(&vmm, "the WRITER variant", "unsafe fn table_at_mut");
        let names_raw_workers = doc.contains("map_mmio_region")
            || doc.contains("rollback_mmio_installs")
            || doc.contains("map_page_install");
        let names_ecam = doc.contains("ecam");
        let mechanism_only =
            doc.contains("kernel-table mut accessor") && !doc.contains("writers are");
        assert!(
            names_raw_workers || (names_ecam && mechanism_only),
            "F-CVU-REV-1 unhealed: the doc's kernel-PML4 writer class \
             still omits map_mmio_region/rollback_mmio_installs (raw \
             workers under VMM.lock()) and the ecam.rs twin site -- \
             'writers are VMM.lock() callers of the *_no_flush twins' \
             is false as stated"
        );
    }

    /// F-CVU-REV-2 (n): F-VU-REV-4 residual -- the door-path
    /// panic walk is not transitive-clean:
    /// `alloc_zeroed_table` still `.expect("...Direct map
    /// overflow while zeroing page table")` (vmm.rs:1791),
    /// reachable from SYS_VSPACE_CREATE through the
    /// telemetry `map_page` -> `map_page_install` ->
    /// `alloc_table_journaled` chain. Same unreachable-with-
    /// real-phys caveat as the healed sites; the "no user-
    /// triggerable panic" claim is falsified one level deep.
    /// FIXED: alloc_zeroed_table propagates the
    /// unnameable-frame failure as None (map_page then
    /// Errs and the telemetry arm reclaims), or the direct-
    /// map bound is proven for every PMM phys.
    #[test]
    fn defect_n_cvu_rev2_door_path_transitive_panic() {
        let vmm = read_anchor(VMM_RS);
        let alloc = span(&vmm, "fn alloc_zeroed_table", "\n    }\n");
        let panics = find(alloc, ".expect(") + find(alloc, ".unwrap()");
        assert_eq!(
            panics, 0,
            "F-CVU-REV-2 unhealed: {panics} panic site(s) in \
             alloc_zeroed_table remain reachable from the \
             VSPACE_CREATE door via the telemetry map chain"
        );
    }

    /// F-CVU-REV-3 (n): F-VU-REV-5 residual -- the confirm
    /// stabilizes only recover; a same-function disarm+rearm
    /// ABA republishes the identical triple, so a reader can
    /// still observe (r=R, start=0 from the clear window,
    /// end=E, confirm=R) -- the phantom [0,E) window admits
    /// any kernel rip < E for a wrong redirect.
    /// FIXED: the reader re-loads the FULL triple (start +
    /// end confirmed too) and compares all three, OR a
    /// sequence/epoch cell guards the record.
    #[test]
    fn defect_n_cvu_rev3_confirm_stabilizes_triple() {
        let intr = read_anchor(INT_RS);
        let red = span(&intr, "fn usercopy_redirect_target", "\n}\n");
        let start_loads = find(red, "usercopy_start_rip.load(Ordering::Acquire)");
        let end_loads = find(red, "usercopy_end_rip.load(Ordering::Acquire)");
        let seq_guard =
            red.contains("usercopy_recovery_seq") || red.contains("usercopy_recovery_epoch");
        assert!(
            (start_loads >= 2 && end_loads >= 2) || seq_guard,
            "F-CVU-REV-3 unhealed: the confirm covers recover only -- \
             the bounds pair can still tear to (0,E) under a same-fn \
             rearm ABA, admitting a phantom [0,E) redirect window"
        );
    }
}
