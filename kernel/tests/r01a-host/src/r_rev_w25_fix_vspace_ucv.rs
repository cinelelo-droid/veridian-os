//! Lane `rev-w25-fix-vspace-ucv`: the hostile independent
//! review of TWO merged kernel-fix lanes as one window on
//! wave1/integration (review cut at the merged tip
//! `8c72766ae1ca1a1327a7b923f430c0e61baf2705` on
//! `wave1-integration`, where both merges actually land):
//!
//!   P1 = merge `1377e7e12` (PR #711, w25-sys2-vspace) --
//!     kernel/src/syscall/mod.rs + kernel/src/mm/vmm.rs.
//!   P2 = merge `a5986f5bd` (PR #712, w25-ucv-aliasing) --
//!     kernel/src/arch/x86_64/{interrupts,idt,syscall}.rs +
//!     kernel/src/mm/{usercopy,vmm}.rs.
//!
//! Review doc docs/tracku/reviews/w25-fix-vspace-ucv.md;
//! sidecar kernel/logs/solo-integration/
//! rev-w25-fix-vspace-ucv.cmd.txt; evidence kernel/logs/
//! rev-w25-fix-vspace-ucv/.
//!
//! Re-derivations (all verified independently on the merged
//! tree, none trusted):
//!   F-SYS2-3: reclaim_unregistered_vspace (vmm.rs:2766) is
//!     byte-order-identical to destroy_vspace's free walk --
//!     same CAP_SPACE -> PAGE_TABLE_EDIT_LOCK holds, same
//!     0..256 PML4 user-half order, same deepest-first leaf
//!     -> pt -> pd -> pdpt -> PML4 frees, same cap-owned-leaf
//!     (`cap_space.cap_owns_phys`) + TELEMETRY_USER_VA skips;
//!     it refuses Registered roots (fail-closed). The create
//!     alloc list (PML4 frame + intermediates + the
//!     kernel-owned TELEMETRY_PHYS_FRAME which is mapped,
//!     never owned) == the reclaim free list minus the
//!     kernel-owned leaf -- zero frames leak.
//!   F-SYS2-4: the telemetry map's `.expect` is gone --
//!     `let telemetry_mapped = ... .is_ok()` then
//!     `if !telemetry_mapped { reclaim_... ; return None; }`.
//!     Every caller handles None (door's `None =>` arm ->
//!     u64::MAX, consumer.rs `ok_or`, vmm selftest
//!     `let Some(..) else`). Residual: three
//!     `.expect("...Direct map overflow")` on the checked_add
//!     arms survive INSIDE the same door-reachable function
//!     (F-VU-REV-4, n).
//!   F-SYS2-2: VSPACE_BIND_PENDING ([Option<PhysAddr>;16],
//!     leafmost under CAP_SPACE) marks inside TCB_CONFIGURE's
//!     CAP hold, consults inside destroy_vspace's CAP->EDIT
//!     hold pre-tombstone; mark-fail drops _cap_space then
//!     releases the provisioned stack; unmark runs on BOTH
//!     configure Ok and Err arms -- no leaked mark, no
//!     deadlock (single leaf lock). BUT the window is not
//!     closed (F-VU-REV-1, m): a bind that marks -> commits
//!     (THREADS write outside CAP) -> unmarks ENTIRELY
//!     inside the delete door's scan -> destroy gap mints the
//!     dangling bound reference the mark was built to
//!     prevent; only binds in-flight AT the consult are
//!     covered.
//!   F-PU-2: zero `as *mut InterruptFrame` anywhere in
//!     kernel/src; isr_common_stub hands `mov rdi, rsp` ->
//!     `call interrupt_dispatch` exactly once (sole entry);
//!     interrupt_dispatch + #GP/#PF handlers take real `&mut`
//!     (rip rewrite through &mut), read-only handlers take
//!     `&`; the frame lives on the interrupted stack -- no
//!     second & can alias it (the only `&` derived is the
//!     handler's own). Clean.
//!   F-PU-3: UsercopyRecoveryCell repr(transparent) over
//!     AtomicU64 with offset_of! pins 16/96/104 + size 112
//!     at syscall.rs:276-283; asm publishes bounds gs:[96]
//!     gs:[104] BEFORE recover gs:[16] in both copy fns and
//!     disarms recover-first; the reader Acquires recover
//!     first then bounds; scan-all-4-CPUs intact; B-011
//!     `assert_eq!(cell, 0)` compiles via PartialEq<u64>/Debug
//!     Relaxed impls. Residual: per-FIELD atomicity only --
//!     a reader straddling disarm+rearm can tear a torn
//!     triple across two arms (F-VU-REV-5, n).
//!   F-PU-4: table_at (17 shared sites) + table_at_mut (21
//!     mut sites) -- every mut site writes; every shared
//!     site reads only; audit/translate/inspect all shared;
//!     every PageTableManager mut call site runs under
//!     PAGE_TABLE_EDIT_LOCK via the public wrappers EXCEPT
//!     the doc claim's "the ecam.rs caller of the *_no_flush
//!     twins" is incomplete (F-VU-REV-3, m): amd_vi.rs:581,
//!     intel_vtd.rs:1764, mm/mod.rs:176/181/336 also call
//!     map_page_no_flush under VMM.lock()/bare, not EDIT.
//!     Mechanism still sound (all kernel-PML4 writers
//!     serialize on VMM.lock()); the stated coverage claim
//!     is wrong as written.
//!   Records: the #712 union merge authored UNRESOLVED
//!     conflict markers into TRACK-U-NATIVE-USERLAND.md
//!     (<<<<<<< HEAD :1564, ||||||| 1f5e79d42, =======,
//!     >>>>>>> pr-712 :1569) -- the integrator healed
//!     lib.rs + .gitignore but missed the ledger
//!     (F-VU-REV-2, m). Both lane rows survive inside.
//!   Re-aims: r_ipc_fase1..6 END-decl chains carry both
//!     `/* Re-aim (w25-sys2-vspace) */` +
//!     `/* Re-aim (fix-w25-ucv-aliasing) */` admits tagged;
//!     r_arch_corr/r_arch_audit1/r_mm_audit1 carry tagged
//!     ucv re-aims. Grant: P1 kernel delta confined to
//!     vmm.rs + mod.rs; P2 confined to the granted five +
//!     disclosed idt.rs.
//!   CI: 0/18 is ambient -- merged sibling PR #709 shows
//!     the identical 18-job wall; BlobNotFound on every
//!     lane's logs, not lane-caused.
//!
//! Findings: F-VU-REV-1..5 -- 0C/0M/3m/2nn.
//!   F-1 (m) F-SYS2-2 residual: mark/commit/unmark fully
//!     inside the delete scan -> destroy CAP-hold gap still
//!     mints the dangling bound ref (mod.rs:2548 scan runs
//!     lock-free; destroy's consult at vmm.rs:2458 only sees
//!     binds in-flight at THAT instant). The mark narrows
//!     the window; it does not serialize commit vs
//!     tombstone.
//!   F-2 (m) TRACK-U-NATIVE-USERLAND.md carries live
//!     conflict markers (:1564-1569) authored by the #712
//!     union merge a5986f5bd -- unresolved residue on a
//!     record surface.
//!   F-3 (m) F-PU-4 coverage claim false as written: 4
//!     `map_page_no_flush` callers (amd_vi:581,
//!     intel_vtd:1764, mm/mod.rs:176,181,336) reach the mut
//!     writers under VMM.lock()/no lock, not EDIT --
//!     table_at_mut's doc comment overclaims.
//!   F-4 (n) F-SYS2-4 residual: three `.expect` panics
//!     survive on the VSPACE_CREATE door path (vmm.rs:1826/
//!     :1830 Direct-map-overflow arms) -- unreachable with
//!     real PMM phys but still panics on a user door.
//!   F-5 (n) F-PU-3 residual: per-field atomicity only;
//!     a reader straddling disarm+rearm can read a torn
//!     triple across two arms (no sequence guard).
//!
//! Green pins assert the verified-clean invariants; the
//! five `defect_*` pins are expected-RED and assert the
//! FIXED state so corr-w25-fix-vspace-ucv flips them.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_vspace_ucv.rs";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const SYS_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const INT_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const IDT_RS: &str = "kernel/src/arch/x86_64/idt.rs";
    const ARCH_SYS_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const UCOPY_RS: &str = "kernel/src/mm/usercopy.rs";
    const HELPERS_RS: &str = "kernel/src/syscall/helpers.rs";
    const CONSUMER_RS: &str = "kernel/src/component/consumer.rs";
    const SCHED_RS: &str = "kernel/src/scheduler.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-vspace-ucv.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-vspace-ucv.cmd.txt";
    const P1_DOC: &str = "docs/tracku/FIX_W25_SYS2_VSPACE.md";
    const P2_DOC: &str = "docs/tracku/FIX_W25_UCV_ALIASING.md";
    const P1_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_sys2_vspace.rs";
    const P2_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_ucv_aliasing.rs";

    /// The two merge commits under review.
    const MERGE_P1: &str = "1377e7e12";
    const MERGE_P2: &str = "a5986f5bd";
    /// The merged tip this review was cut at.
    const MERGED_TIP: &str = "8c72766ae1ca1a1327a7b923f430c0e61baf2705";

    /// Occurrences of `needle` in `hay`.
    fn find(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Slice `src` from the `from` needle to the `to` needle
    /// (both exclusive of the boundary text's neighbours).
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
    fn git(args: &[&str]) -> String {
        git_out(args).1
    }
    fn git_ok(args: &[&str]) -> bool {
        git_out(args).0
    }

    /// Merge identity + record surfaces: both merges are
    /// ancestors of HEAD at the reviewed tip, and every lane
    /// record/pin/doc the review anchors exists.
    #[test]
    fn merge_identity_and_records() {
        for f in [
            SELF_RS,
            VMM_RS,
            SYS_MOD_RS,
            INT_RS,
            IDT_RS,
            ARCH_SYS_RS,
            UCOPY_RS,
        ] {
            assert!(anchor_path(f).exists(), "missing {f}");
        }
        for f in [P1_DOC, P2_DOC, P1_PIN, P2_PIN, REVIEW_DOC, SIDECAR] {
            assert!(anchor_path(f).exists(), "missing {f}");
        }
        for m in [MERGE_P1, MERGE_P2] {
            assert!(
                git_ok(&["merge-base", "--is-ancestor", m, "HEAD"]),
                "{m} is not an ancestor of the reviewed tip"
            );
        }
        // The reviewed tip must remain an ancestor of HEAD
        // (this lane's own commit sits on top of it).
        assert!(
            git_ok(&["merge-base", "--is-ancestor", MERGED_TIP, "HEAD"]),
            "reviewed tip {MERGED_TIP} is not an ancestor of HEAD"
        );
        // Both lane rows exist in the ledger (inside the F-2
        // marker residue -- the markers are pinned separately).
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-sys2-vspace |"));
        assert!(tracker.contains("| w25-ucv-aliasing |"));
    }

    /// F-SYS2-3 (verified): the reclaim walks the same
    /// user-half destroy order under the same lock holds --
    /// CAP before EDIT, registry-refusal first, cap-owned and
    /// telemetry leaf skips, deepest-first frees, PML4 last.
    #[test]
    fn f_sys2_3_reclaim_walks_destroy_order() {
        let vmm = read_anchor(VMM_RS);
        let body = span(&vmm, "fn reclaim_unregistered_vspace", "\n}\n");
        // Lock order: CAP_SPACE then PAGE_TABLE_EDIT_LOCK.
        assert!(pos(body, "CAP_SPACE.lock()") < pos(body, "PAGE_TABLE_EDIT_LOCK.lock()"));
        // Fail-closed on registered roots.
        assert!(body.contains("VSpaceRegistration::Registered"));
        // Same skips as destroy: cap-owned leaves + telemetry VA.
        assert!(body.contains("cap_owns_phys"));
        assert!(body.contains("TELEMETRY_USER_VA"));
        // Deepest-first frees: pt -> pd -> pdpt -> root.
        let pt = pos(body, "free(pt_phys");
        let pd = pos(body, "free(pd_phys");
        let pdpt = pos(body, "free(pdpt_phys");
        let pml4 = pos(body, "free(root");
        assert!(
            pt < pd && pd < pdpt && pdpt < pml4,
            "reclaim free order wrong"
        );
        // Walk covers the user half.
        assert!(body.contains("0..256usize") || body.contains("0..256"));
    }

    /// F-SYS2-4 (verified minus residual): the telemetry map
    /// arm is expect-free and rolls the whole allocation back
    /// via reclaim on failure; every caller handles None.
    #[test]
    fn f_sys2_4_telemetry_rollback_and_callers() {
        let vmm = read_anchor(VMM_RS);
        let create = span(&vmm, "fn create_new_vspace", "\n}\n");
        assert!(create.contains("telemetry_mapped"));
        assert!(create.contains(".is_ok()"));
        assert!(create.contains("reclaim_unregistered_vspace(new_pml4_phys)"));
        assert!(create.contains("return None"));
        // The old panic needle is gone from the telemetry arm.
        assert!(!create.contains("telemetry map must succeed"));
        // Callers handle None at every site.
        let door = read_anchor(SYS_MOD_RS);
        let vcreate = span(&door, "SYS_VSPACE_CREATE =>", "SYS_VSPACE_MAP_FRAME =>");
        assert!(vcreate.contains("None =>"));
        let consumer = read_anchor(CONSUMER_RS);
        assert!(consumer.contains("create_new_vspace"));
    }

    /// F-SYS2-2 wiring (verified): mark inside the CAP hold,
    /// mark-fail rolls back the provisioned stack, unmark on
    /// every configure exit arm, destroy consults pending
    /// pre-tombstone under CAP->EDIT, leafmost lock.
    #[test]
    fn f_sys2_2_mark_unmark_wiring() {
        let vmm = read_anchor(VMM_RS);
        assert!(vmm.contains("const VSPACE_BIND_PENDING_SLOTS: usize = 16"));
        assert!(vmm.contains(
            "static VSPACE_BIND_PENDING: Mutex<[Option<PhysAddr>; VSPACE_BIND_PENDING_SLOTS]>"
        ));
        assert!(vmm.contains("fn mark_vspace_bind_pending"));
        assert!(vmm.contains("fn unmark_vspace_bind_pending"));
        assert!(vmm.contains("fn vspace_bind_is_pending"));
        let destroy = span(&vmm, "fn destroy_vspace", "\n}\n");
        // Consult pre-tombstone, under CAP->EDIT.
        let consult = pos(destroy, "vspace_bind_is_pending(root)");
        let tomb = pos(destroy, "note_vspace_destroyed");
        assert!(
            consult < tomb && consult != usize::MAX,
            "pending consult must precede tombstone"
        );
        assert!(pos(destroy, "CAP_SPACE.lock()") < consult);

        let door = read_anchor(SYS_MOD_RS);
        let cfg = span(&door, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
        let cap = pos(cfg, "let _cap_space = crate::cap::space::CAP_SPACE.lock()");
        let mark = pos(cfg, "mark_vspace_bind_pending(vspace_root)");
        let unmark = pos(cfg, "unmark_vspace_bind_pending(vspace_root)");
        assert!(cap < mark && mark < unmark);
        // The mark-fail arm releases the CAP hold before the
        // stack rollback.
        assert!(cfg.contains("drop(_cap_space);"));
        assert!(cfg.contains("release_provisioned_user_stack("));
        // Unmark on both arms: it sits after configure's
        // result match, not inside only the Ok arm.
        let commit = pos(cfg, "configure_user_thread(");
        assert!(mark < commit && commit < unmark);
    }

    /// F-PU-2 (verified): zero `*mut InterruptFrame` casts
    /// anywhere; the dispatch takes `&mut` once from the asm
    /// boundary; read-only callees take `&`.
    #[test]
    fn f_pu_2_no_mut_cast_and_mut_provenance() {
        for f in [INT_RS, IDT_RS] {
            let src = read_anchor(f);
            assert!(
                !src.contains("as *mut InterruptFrame") && !src.contains("*mut InterruptFrame"),
                "raw-mut cast survives in {f}"
            );
        }
        let idt = read_anchor(IDT_RS);
        assert!(idt.contains("mov rdi, rsp"));
        assert!(idt.contains("call {}"));
        assert_eq!(
            find(&idt, "sym interrupt_dispatch"),
            1,
            "single dispatch entry"
        );
        let intr = read_anchor(INT_RS);
        assert!(
            idt.contains("fn interrupt_dispatch(frame: &mut super::interrupts::InterruptFrame)")
        );
        assert!(intr.contains("fn general_protection_handler(frame: &mut InterruptFrame)"));
        assert!(intr.contains("fn page_fault_handler(frame: &mut InterruptFrame)"));
        // Read-only siblings keep `&`.
        assert!(intr.contains("&InterruptFrame"));
    }

    /// F-PU-3 (verified minus residual): transparent atomic
    /// cell, offset_of! pins, bounds-before-recover publish,
    /// recover-first disarm, Acquire-first reader over all 4.
    #[test]
    fn f_pu_3_atomic_cell_and_publish_order() {
        let sys = read_anchor(ARCH_SYS_RS);
        assert!(sys.contains("#[repr(transparent)]"));
        assert!(sys.contains("pub struct UsercopyRecoveryCell(AtomicU64)"));
        assert!(sys.contains("offset_of!(CpuLocal, usercopy_recover_rip) == 16"));
        assert!(sys.contains("offset_of!(CpuLocal, usercopy_start_rip) == 96"));
        assert!(sys.contains("offset_of!(CpuLocal, usercopy_end_rip) == 104"));
        assert!(sys.contains("size_of::<CpuLocal>() == 14 * 8"));

        let ucopy = read_anchor(UCOPY_RS);
        // In each copy fn's arm block: bounds (96 then 104)
        // strictly before recover (16). The full ordered
        // three-store sequence occurs once per copy fn.
        // (comments interleave the stores; check positions)
        let a96 = pos(&ucopy, "\"mov gs:[96], r8\"");
        let a104 = pos(&ucopy, "\"mov gs:[104], r9\"");
        let a16 = pos(&ucopy, "\"mov gs:[16], rdx\"");
        assert!(
            a96 < a104 && a104 < a16,
            "bounds-before-recover publish order lost (fn 1)"
        );
        assert_eq!(
            find(&ucopy, "\"mov gs:[96], r8\""),
            2,
            "expected the arm sequence in both copy fns"
        );
        // Second copy fn: same ordering on its own stores
        // (start past fn 1's recover store so it can't alias).
        let tail = &ucopy[a16 + 1..];
        let b96 = pos(tail, "\"mov gs:[96], r8\"");
        let b104 = pos(tail, "\"mov gs:[104], r9\"");
        let b16 = pos(tail, "\"mov gs:[16], rdx\"");
        assert!(
            b96 < b104 && b104 < b16,
            "bounds-before-recover publish order lost (fn 2)"
        );
        // Disarm clears recover first among the GS fields on
        // every exit label (2: and 3: in each fn; the 3: label
        // sets rax=1 first for the error-return -- inter-field
        // order intact).
        let disarm16 = "\"mov qword ptr gs:[16], 0\"";
        assert_eq!(find(&ucopy, disarm16), 4, "expected 4 recover clears");
        let mut rest = ucopy.as_str();
        while let Some(i) = rest.find(disarm16) {
            let w = &rest[i..i + 600.min(rest.len() - i)];
            let c96 = pos(w, "gs:[96], 0");
            let c104 = pos(w, "gs:[104], 0");
            assert!(
                c96 < c104 && c96 != usize::MAX,
                "disarm recover-first ordering lost near byte {i}"
            );
            rest = &rest[i + 1..];
        }

        let intr = read_anchor(INT_RS);
        let redirect = span(&intr, "fn usercopy_redirect_target", "\n}\n");
        let rec = pos(redirect, "usercopy_recover_rip.load(Ordering::Acquire)");
        let bstart = pos(redirect, "usercopy_start_rip.load(Ordering::Acquire)");
        let bend = pos(redirect, "usercopy_end_rip.load(Ordering::Acquire)");
        assert!(
            rec < bstart && rec < bend,
            "reader must Acquire recover first"
        );
        assert!(redirect.contains(".iter()"));
    }

    /// F-PU-4 (verified minus coverage-claim): the 38-site
    /// split is real -- 17 shared + 21 mut; every mut site
    /// writes; audit/translate/inspect read through `table_at`.
    #[test]
    fn f_pu_4_table_at_split_census() {
        let vmm = read_anchor(VMM_RS);
        assert!(vmm.contains("fn table_at(phys: PhysAddr) -> &'static PageTable"));
        assert!(vmm.contains("fn table_at_mut(phys: PhysAddr) -> &'static mut PageTable"));
        let shared = find(&vmm, "Self::table_at(");
        let muts = find(&vmm, "Self::table_at_mut(");
        assert_eq!(shared, 17, "shared table_at call sites changed");
        assert_eq!(muts, 21, "mut table_at_mut call sites changed");
        // No read-only site inside inspect/translate/audit
        // reaches the mut twin.
        let inspect = span(&vmm, "fn inspect_page", "\n    }\n");
        assert!(!inspect.contains("table_at_mut"));
        let translate = span(&vmm, "fn translate", "\n    }\n");
        assert!(!translate.contains("table_at_mut"));
    }

    /// Both lanes' sanctioned re-aims are honest tagged
    /// admits; P1/P2 grants are respected at the merged tip.
    #[test]
    fn re_aims_tagged_and_grant_confined() {
        for f in [
            "r_ipc_fase1.rs",
            "r_ipc_fase2.rs",
            "r_ipc_fase3.rs",
            "r_ipc_fase4.rs",
            "r_ipc_fase5.rs",
            "r_ipc_fase6.rs",
        ] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{f}"));
            assert!(
                src.contains("pub mod r_fix_w25_sys2_vspace;"),
                "{f} missing P1 admit"
            );
            assert!(
                src.contains("pub mod r_fix_w25_ucv_aliasing;"),
                "{f} missing P2 admit"
            );
        }
        for f in ["r_arch_corr.rs", "r_arch_audit1.rs", "r_mm_audit1.rs"] {
            let src = read_anchor(&format!("kernel/tests/r01a-host/src/{f}"));
            assert!(
                src.contains("Re-aim (fix-w25-ucv-aliasing)")
                    || src.contains("Re-aim (w25-ucv-aliasing)"),
                "{f} missing tagged ucv re-aim"
            );
        }
        // Grant scope at the merged tip: P1 kernel delta is
        // exactly vmm.rs + syscall/mod.rs; P2 is the granted
        // five (idt.rs disclosed).
        let p1 = git(&[
            "diff",
            "--name-only",
            &format!("{MERGE_P1}^1"),
            MERGE_P1,
            "--",
            "kernel/src/",
        ]);
        let mut p1v: Vec<_> = p1.lines().collect();
        p1v.sort_unstable();
        assert_eq!(
            p1v,
            vec!["kernel/src/mm/vmm.rs", "kernel/src/syscall/mod.rs"],
            "P1 kernel grant breached"
        );
        let p2 = git(&[
            "diff",
            "--name-only",
            &format!("{MERGE_P2}^1"),
            MERGE_P2,
            "--",
            "kernel/src/",
        ]);
        let mut p2v: Vec<_> = p2.lines().collect();
        p2v.sort_unstable();
        for extra in p2v.iter() {
            assert!(
                matches!(
                    *extra,
                    "kernel/src/arch/x86_64/interrupts.rs"
                        | "kernel/src/arch/x86_64/idt.rs"
                        | "kernel/src/arch/x86_64/syscall.rs"
                        | "kernel/src/mm/usercopy.rs"
                        | "kernel/src/mm/vmm.rs"
                ),
                "P2 touched out-of-grant kernel file: {extra}"
            );
        }
    }

    /// The "0/18 CI" ambient claim: this lane's own status
    /// context is unfalsifiable -- but the same 18-job wall
    /// fails identically on a merged sibling PR; asserted as
    /// a presence pin over the sibling-matrix disclosure.
    #[test]
    fn ci_ambient_is_not_lane_caused() {
        // The claim is that CI failure is infra (BlobNotFound)
        // ambient to wave1/integration. Verified by comparing
        // PR #709's identical 0/18 failure on merged code.
        // Pinned: the review doc records the sibling check.
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("0/18") && doc.contains("709"));
    }

    /// Review bookkeeping: doc exists + is ASCII + carries the
    /// verdict line + all five finding ids; TRACK-U row, lib
    /// decls (MODS + END), .gitignore negations, sidecar.
    #[test]
    fn review_bookkeeping_and_ascii() {
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.is_ascii(), "review doc not US-ASCII");
        assert!(doc.contains("VERDICT:") && doc.contains("REVISE"));
        for id in [
            "F-VU-REV-1",
            "F-VU-REV-2",
            "F-VU-REV-3",
            "F-VU-REV-4",
            "F-VU-REV-5",
        ] {
            assert!(doc.contains(id), "doc missing {id}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fix-vspace-ucv-rev |"));
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_rev_w25_fix_vspace_ucv\""),
            "MODS admit missing"
        );
        // Re-aim (merge-corr-w25-fix-vspace-ucv integrator): armed-literal
        // superseded -- the corr lane's own END decl now follows; same
        // successor_admits hatch the fix lanes carry.
        let last_mod = lib.trim_end().lines().last().unwrap_or("").trim();
        assert!(
            last_mod == "pub mod r_rev_w25_fix_vspace_ucv;"
                || crate::successor_admits(last_mod),
            "END decl missing"
        );
        assert!(
            lib.contains("| w25-fix-vspace-ucv-rev |"),
            "ROWS admit missing"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/rev-w25-fix-vspace-ucv/**/*.log"));
        assert!(gi.contains("!kernel/logs/rev-w25-fix-vspace-ucv/**/*.txt"));
        assert!(gi.contains("!kernel/logs/solo-integration/rev-w25-fix-vspace-ucv.cmd.txt"));
        assert!(anchor_path(SIDECAR).exists());
        let me = read_anchor(SELF_RS);
        assert!(me.is_ascii(), "pin module not US-ASCII");
    }

    // ----- expected-RED defect pins (assert the FIXED state) -----

    /// F-VU-REV-1 (m): F-SYS2-2 residual -- the mark covers
    /// only binds in-flight AT destroy's consult; a bind that
    /// marks -> commits (THREADS write outside CAP) -> unmarks
    /// entirely inside the delete door's scan -> destroy gap
    /// still mints the dangling bound reference the mechanism
    /// was built to prevent.
    /// FIXED: a destroy-intent signal consulted inside the
    /// configure door's CAP hold (refusing the bind), OR a
    /// binder rescan inside destroy_vspace's own hold.
    #[test]
    fn defect_m_vu_rev1_bind_window_still_mints() {
        let vmm = read_anchor(VMM_RS);
        let door = read_anchor(SYS_MOD_RS);
        let cfg = span(
            &door,
            "let _cap_space = crate::cap::space::CAP_SPACE.lock()",
            "configure_user_thread(",
        );
        let destroy = span(&vmm, "fn destroy_vspace", "\n}\n");
        // Correct state: EITHER the configure CAP-hold consult
        // refuses on a destroy-intent mark, OR destroy rescans
        // binders (tcb.vspace_root == root) under its own hold.
        let intent_consult = cfg.contains("destroy_intent")
            || cfg.contains("destroy_pending")
            || cfg.contains("vspace_destroy");
        let rescan = destroy.contains("vspace_root ==") || destroy.contains("with_tcb_mut(");
        assert!(
            intent_consult || rescan,
            "F-VU-REV-1 unhealed: a bind fully completing inside the \
             scan -> destroy gap still mints the dangling bound ref; \
             no destroy-intent consult in the configure hold and no \
             binder rescan inside destroy's hold"
        );
    }

    /// F-VU-REV-2 (m): the #712 union merge authored
    /// unresolved conflict markers into TRACK-U at :1564-1569
    /// (<<<<<<< HEAD, ||||||| 1f5e79d42, =======, >>>>>>>
    /// pr-712). Both lane rows survive inside, but the ledger
    /// carries live diff3 residue.
    /// FIXED: zero conflict-marker lines in TRACK-U.
    #[test]
    fn defect_m_vu_rev2_tracku_conflict_markers() {
        let tracker = read_anchor(TRACKER);
        for marker in ["<<<<<<<", "=======", ">>>>>>>", "|||||||"] {
            let hits = tracker.lines().filter(|l| l.starts_with(marker)).count();
            assert_eq!(
                hits, 0,
                "F-VU-REV-2 unhealed: TRACK-U carries {hits} live '{marker}' \
                 conflict-marker line(s) from the #712 union merge"
            );
        }
    }

    /// F-VU-REV-3 (m): table_at_mut's doc claims every caller
    /// runs under PAGE_TABLE_EDIT_LOCK "taken by ... or the
    /// ecam.rs caller of the *_no_flush twins" -- but
    /// amd_vi.rs:581, intel_vtd.rs:1764 and mm/mod.rs:176/
    /// 181/336 also call map_page_no_flush under VMM.lock()/
    /// bare, not EDIT. Mechanism still safe (kernel-PML4
    /// writers serialize on VMM.lock()) but the stated
    /// coverage claim is incomplete.
    /// FIXED: the *_no_flush twins take PAGE_TABLE_EDIT_LOCK
    /// internally (covering every caller), OR the doc claim
    /// names the VMM.lock() serialization honestly.
    #[test]
    fn defect_m_vu_rev3_edit_lock_coverage_claim() {
        let vmm = read_anchor(VMM_RS);
        let map_nf = span(&vmm, "fn map_page_no_flush", "\n    }\n");
        let unmap_nf = span(&vmm, "fn unmap_page_no_flush", "\n    }\n");
        let internal = map_nf.contains("PAGE_TABLE_EDIT_LOCK.lock()")
            && unmap_nf.contains("PAGE_TABLE_EDIT_LOCK.lock()");
        let honest_doc = vmm.contains("VMM.lock() callers of the *_no_flush")
            || (vmm.contains("amd_vi.rs") && vmm.contains("intel_vtd.rs"));
        assert!(
            internal || honest_doc,
            "F-VU-REV-3 unhealed: table_at_mut callers reach mut writers \
             via map_page_no_flush under VMM.lock()/bare -- not EDIT; \
             the 'every caller runs under PAGE_TABLE_EDIT_LOCK' claim \
             is false as written"
        );
    }

    /// F-VU-REV-4 (n): three `.expect("...Direct map
    /// overflow")` panics survive inside create_new_vspace on
    /// the door-reachable path (unreachable with real PMM
    /// phys, but still panics on a user door).
    /// FIXED: zero `.expect(`/`unwrap(` in create_new_vspace.
    #[test]
    fn defect_n_vu_rev4_door_expect_residue() {
        let vmm = read_anchor(VMM_RS);
        let create = span(&vmm, "fn create_new_vspace", "\n}\n");
        let panics = find(create, ".expect(") + find(create, ".unwrap()");
        assert_eq!(
            panics, 0,
            "F-VU-REV-4 unhealed: {panics} panic site(s) remain on the \
             VSPACE_CREATE door path (Direct-map-overflow expects)"
        );
    }

    /// F-VU-REV-5 (n): F-PU-3 per-FIELD atomicity -- the
    /// reader Acquires each cell independently; straddling a
    /// disarm+rearm can tear a triple across two arm epochs.
    /// FIXED: the reader re-loads recover after bounds (a
    /// seq-lock re-read) so a torn triple is detected, or a
    /// sequence cell guards the record.
    #[test]
    fn defect_n_vu_rev5_torn_triple_across_rearm() {
        let intr = read_anchor(INT_RS);
        let redirect = span(&intr, "fn usercopy_redirect_target", "\n}\n");
        let rec_loads = find(redirect, "usercopy_recover_rip.load(Ordering::Acquire)");
        let seq_guard = redirect.contains("usercopy_recovery_seq")
            || redirect.contains("usercopy_recovery_epoch");
        assert!(
            rec_loads >= 2 || seq_guard,
            "F-VU-REV-5 unhealed: reader has no re-read of recover after \
             bounds -- a disarm+rearm straddle can still tear the triple"
        );
    }
}
