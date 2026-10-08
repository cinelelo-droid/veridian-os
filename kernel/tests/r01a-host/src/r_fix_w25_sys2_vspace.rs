//! FIX lane -- `w25-sys2-vspace` (branched off
//! `origin/wave1/integration` tip `1f5e79d42`): closes the
//! three VSpace-lifecycle findings of the audit SHA
//! ~d03ae3ab4 survey, all re-located on the lane base.
//!
//!  F-SYS2-3 (P1, `SYS_VSPACE_CREATE`,
//!      kernel/src/syscall/mod.rs): the door allocated a PML4
//!      via `create_new_vspace` and, when
//!      `register_created_vspace` refused (full 128-slot
//!      registry or a tombstoned incarnation), returned
//!      `u64::MAX` WITHOUT reclaiming it -- a
//!      user-triggerable physmem leak (loop create->fill).
//!      RULING: the None arm now calls
//!      `reclaim_unregistered_vspace`, which walks the fresh
//!      vspace's user half in destroy order (leaves skipped
//!      when cap-owned or the kernel-owned telemetry frame;
//!      tables deepest-first; PML4 last).
//!
//!  F-SYS2-4 (P1, `create_new_vspace`,
//!      kernel/src/mm/vmm.rs): the telemetry map ended in
//!      `.expect("page table OOM during boot")`, but create
//!      is reachable from the VSPACE_CREATE door -- under
//!      memory pressure a user create panicked the kernel.
//!      RULING: the map result now propagates -- a failed
//!      map rolls the whole create back (PML4 + whatever
//!      intermediate tables the partial map installed return
//!      to the PMM via `reclaim_unregistered_vspace`) and
//!      the caller sees `None`. The other entry-gate
//!      `.expect`s (direct-map overflow invariants) stay.
//!
//!  F-SYS2-2 (P1, `SYS_TCB_DELETE` x `SYS_TCB_CONFIGURE`,
//!      kernel/src/syscall/mod.rs + mm/vmm.rs): the
//!      last-binder scan and `destroy_vspace` ran under
//!      separate acquisitions, so a TCB_CONFIGURE bind could
//!      commit between the scan and the tombstone -- a
//!      dangling bound reference on reclaimed tables (the
//!      documented 28-rev F-8 residual). RULING (the smaller
//!      correct mechanism): the configure door marks the
//!      root bind-pending inside its existing CAP_SPACE
//!      consult hold and unmarks it after the THREADS-side
//!      commit; `destroy_vspace` consults the mark inside
//!      its own CAP_SPACE hold pre-tombstone and refuses the
//!      reclaim. Every interleaving resolves: a committed
//!      binder is caught by the scan, an in-flight binder by
//!      the mark, and a post-tombstone consult by the
//!      tombstone itself.
//!
//! kernel/src grant: mm/vmm.rs + syscall/mod.rs only.
//! Everything else is records/test-domain: this pin file,
//! the lane doc + sidecar + gate logs, lib.rs x3 admits,
//! the TRACK-U row, and .gitignore negations.
//!
//! Lane doc `docs/tracku/FIX_W25_SYS2_VSPACE.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-sys2-vspace.cmd.txt`;
//! gate logs `kernel/logs/fix-w25-sys2-vspace/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_sys2_vspace.rs";
    /// The lane's own content head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen by the lane's pin-only anchor
    /// commit (PENDING_UNTIL_CONTENT_COMMIT guard below).
    const LANE_HEAD: &str = "26845c2818b4e8837ecb434fd851eb648319d4e5";
    const BASE: &str = "1f5e79d42";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_SYS2_VSPACE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-sys2-vspace.cmd.txt";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// Byte offset of `needle` inside `text`.
    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle).expect("needle missing")
    }

    /// Slice a function body by signature needle -> the next
    /// top-level `}` at column 0 (the file's own style).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = tail.find("\n}\n").map(|i| i + 3).unwrap_or(tail.len());
        &tail[..end]
    }

    /// Slice a syscall arm `SYS_X => {` -> the next `SYS_` arm.
    fn arm<'a>(src: &'a str, open: &str, next: &str) -> &'a str {
        let start = src.find(open).unwrap_or_else(|| panic!("{open} missing"));
        let tail = &src[start..];
        let end = tail.find(next).unwrap_or(tail.len());
        &tail[..end]
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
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

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD to the content commit before running"
        );
        let range = format!("{base}..{LANE_HEAD}");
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

    // === F-SYS2-3: the registration refusal reclaims the PML4.

    /// The VSPACE_CREATE arm's `None` branch of
    /// `register_created_vspace` reclaims the stranded frames
    /// instead of returning bare `u64::MAX`: the reclaim call
    /// sits between the refusal log and the error return, and
    /// names `handle.root`.
    #[test]
    fn f_sys2_3_none_arm_reclaims_pml4() {
        let src = read_anchor(SYSCALL_RS);
        let create = arm(&src, "SYS_VSPACE_CREATE => {", "SYS_VSPACE_MAP_FRAME => {");
        let reg = pos(
            create,
            "register_created_vspace(handle.root, caller_root, handle.generation)",
        );
        let none_arm = &create[reg..];
        let refusal = pos(none_arm, "vspace destroyed before registration");
        let reclaim = pos(none_arm, "reclaim_unregistered_vspace(handle.root)");
        let ret = pos(none_arm, "u64::MAX");
        assert!(
            refusal < reclaim && reclaim < ret,
            "the None arm must reclaim between the refusal log and the error return"
        );
    }

    /// The reclaim primitive exists in vmm.rs and frees in
    /// destroy order: leaf walk first (telemetry + cap-owned
    /// skips kept), then tables deepest-first, the PML4 last.
    #[test]
    fn f_sys2_3_reclaim_walks_in_destroy_order() {
        let vmm = read_anchor(VMM_RS);
        let reclaim = fn_body(&vmm, "pub fn reclaim_unregistered_vspace(");
        assert!(
            reclaim.contains("va == TELEMETRY_USER_VA"),
            "the reclaim lost the telemetry-leaf skip"
        );
        assert!(
            reclaim.contains("cap_space.cap_owns_phys(leaf_phys)"),
            "the reclaim lost the cap-owned leaf skip"
        );
        let pt_free = pos(&reclaim, "pmm.lock().free(pt_phys, 0)");
        let pd_free = pos(&reclaim, "pmm.lock().free(pd_phys, 0)");
        let pdpt_free = pos(&reclaim, "pmm.lock().free(pdpt_phys, 0)");
        let root_free = pos(&reclaim, "pmm.lock().free(root, 0)");
        assert!(
            pt_free < pd_free && pd_free < pdpt_free && pdpt_free < root_free,
            "the reclaim's free order drifted from destroy's"
        );
        // Lock order parity with destroy_vspace.
        let cap = pos(&reclaim, "CAP_SPACE.lock()");
        let edit = pos(&reclaim, "PAGE_TABLE_EDIT_LOCK.lock()");
        assert!(
            cap < edit,
            "the reclaim must take CAP_SPACE before PAGE_TABLE_EDIT_LOCK"
        );
    }

    // === F-SYS2-4: telemetry-map OOM propagates with rollback.

    /// `create_new_vspace`'s telemetry map no longer carries
    /// the `.expect` -- the span from the map call to the
    /// create's failure arm is expect-free and ends in the
    /// reclaim + `return None` rollback.
    #[test]
    fn f_sys2_4_telemetry_oom_propagates() {
        let vmm = read_anchor(VMM_RS);
        let body = fn_body(&vmm, "pub fn create_new_vspace(");
        let map = pos(body, "let telemetry_phys");
        let tail = &body[map..];
        let tail_flat = flat(tail);
        assert!(
            !tail_flat.contains(".expect("),
            "F-SYS2-4: an .expect survives on the create path"
        );
        assert!(
            tail_flat.contains(".is_ok()"),
            "the telemetry map no longer reports its outcome"
        );
        let reclaim = pos(tail, "reclaim_unregistered_vspace(new_pml4_phys)");
        let ret = pos(tail, "return None");
        assert!(
            reclaim < ret,
            "the rollback must reclaim before create returns None"
        );
        // The created-report and the success tail only ever run
        // past the rollback guard.
        let ok_tail = &tail[ret..];
        assert!(
            ok_tail.contains("Some(VSpaceHandle"),
            "create lost its success tail"
        );
    }

    /// The door-visible failure shape is unchanged: callers of
    /// `create_new_vspace` keep reading `Option` -- no new panic
    /// surface, no signature churn.
    #[test]
    fn f_sys2_4_create_signature_unchanged() {
        let vmm = flat(&read_anchor(VMM_RS));
        assert!(
            vmm.contains("pubfncreate_new_vspace(color:Option<usize>)->Option<VSpaceHandle>"),
            "create_new_vspace's Option return moved"
        );
    }

    // === F-SYS2-2: the scan->destroy window is closed.

    /// The mechanism: `SYS_TCB_CONFIGURE` marks the root
    /// bind-pending inside its CAP_SPACE consult hold and
    /// unmarks after `configure_user_thread` answers; the mark
    /// covers the consult-to-commit gap.
    #[test]
    fn f_sys2_2_configure_marks_pending_bind() {
        let src = read_anchor(SYSCALL_RS);
        let conf = arm(&src, "SYS_TCB_CONFIGURE => {", "SYS_TCB_START => {");
        let hold = pos(conf, "CAP_SPACE.lock()");
        let mark = pos(conf, "mark_vspace_bind_pending(vspace_root)");
        assert!(
            hold < mark,
            "the bind-pending mark must land inside the consult hold"
        );
        let commit = pos(conf, "configure_user_thread(");
        let unmark = pos(conf, "unmark_vspace_bind_pending(vspace_root)");
        assert!(
            hold < mark && mark < commit && commit < unmark,
            "mark -> commit -> unmark ordering drifted"
        );
        // The mark-full arm is fail-closed: it releases the
        // provisioned stack before refusing.
        let arm = &conf[mark..commit];
        assert!(
            arm.contains("release_provisioned_user_stack"),
            "the mark-full refusal lost its provisioned-stack release"
        );
    }

    /// `destroy_vspace` consults the set under its own
    /// CAP_SPACE+EDIT hold, pre-tombstone: an in-flight bind
    /// refuses the reclaim like a live binder.
    #[test]
    fn f_sys2_2_destroy_consults_pending_inside_hold() {
        let vmm = read_anchor(VMM_RS);
        let body = fn_body(&vmm, "pub fn destroy_vspace(");
        let cap = pos(body, "CAP_SPACE.lock()");
        let edit = pos(body, "PAGE_TABLE_EDIT_LOCK.lock()");
        let check = pos(body, "vspace_bind_is_pending(root)");
        let tomb = pos(body, "note_vspace_destroyed(");
        assert!(
            cap < edit && edit < check && check < tomb,
            "the bind-pending consult must sit inside the hold, pre-tombstone"
        );
        assert!(
            body.contains("return Err(\"vspace bind in flight\")"),
            "the pending consult must refuse the reclaim"
        );
    }

    /// The set itself: bounded, leafmost-locked, mark/unmark/
    /// consult all present.
    #[test]
    fn f_sys2_2_pending_set_shape() {
        let vmm = flat(&read_anchor(VMM_RS));
        for needle in [
            "staticVSPACE_BIND_PENDING:Mutex<[Option<PhysAddr>;VSPACE_BIND_PENDING_SLOTS]>",
            "pub(crate)fnmark_vspace_bind_pending(root:PhysAddr)->bool",
            "pub(crate)fnunmark_vspace_bind_pending(root:PhysAddr)",
            "fnvspace_bind_is_pending(root:PhysAddr)->bool",
        ] {
            assert!(vmm.contains(needle), "vmm.rs missing {needle}");
        }
    }

    /// The delete arm keeps its pinned shape (the r28_7/r28_8
    /// contracts): scan, registration consult, and the destroy
    /// call are verbatim; the 28.8 comment still names the
    // non-atomic acquisitions while recording the closed
    /// outcome.
    #[test]
    fn f_sys2_2_delete_arm_shape_preserved() {
        let src = read_anchor(SYSCALL_RS);
        let del = arm(&src, "SYS_TCB_DELETE => {", "SYS_TCB_BIND_CURRENT => {");
        for needle in [
            "vspace_registration_state_at(bound_vspace, bound_generation)",
            "destroy_vspace(bound_vspace, bound_generation)",
            "NOT atomic",
            "F-SYS2-2",
        ] {
            assert!(del.contains(needle), "SYS_TCB_DELETE arm missing {needle}");
        }
    }

    // === scope + bookkeeping.

    /// The dispatch's grant covers exactly the two named files:
    /// kernel/src/syscall/mod.rs + kernel/src/mm/vmm.rs. No
    /// other kernel/src, shared, libveridian or init/src byte
    /// differs, and every authored file sits on a declared
    /// surface.
    #[test]
    fn fix_scope_kernel_src_limited_to_grant() {
        let names = diff_names(BASE, &["kernel/src", "shared", "libveridian", "init/src"]);
        assert_eq!(
            names,
            vec![
                "kernel/src/mm/vmm.rs".to_string(),
                "kernel/src/syscall/mod.rs".to_string()
            ],
            "kernel-src bytes touched outside the grant: {names:?}"
        );
        let declared = [
            VMM_RS,
            SYSCALL_RS,
            TRACKER,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
            // ABI-FREEZE record surfaces: the two-body drift
            // (SYS_VSPACE_CREATE + SYS_TCB_CONFIGURE) is covered by
            // the sec.13 record row and the gated --amend rebake.
            "docs/ring0/ABI-FREEZE-1.0.md",
            "conformance/abi-freeze-1.0.manifest.txt",
            // Sanctioned re-aims: the six ipc-fase END-decl chains
            // admit this lane's `pub mod` exactly like every prior
            // END-reaching lane (each tagged
            // `Re-aim (w25-sys2-vspace)`).
            "kernel/tests/r01a-host/src/r_ipc_fase1.rs",
            "kernel/tests/r01a-host/src/r_ipc_fase2.rs",
            "kernel/tests/r01a-host/src/r_ipc_fase3.rs",
            "kernel/tests/r01a-host/src/r_ipc_fase4.rs",
            "kernel/tests/r01a-host/src/r_ipc_fase5.rs",
            "kernel/tests/r01a-host/src/r_ipc_fase6.rs",
        ];
        for f in diff_names(BASE, &["."]) {
            if f.starts_with("kernel/logs/fix-w25-sys2-vspace/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    /// The lane's own bookkeeping: TRACK-U END row, lib.rs x3
    /// admits (sorted MODS + sorted ROWS + END decl), lane doc
    /// + sidecar authored, .gitignore negations, US-ASCII on
    /// authored surfaces.
    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-sys2-vspace |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "w25-sys2-vspace");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_sys2_vspace;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_sys2_vspace;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_sys2_vspace\""), "MODS admit");
        assert!(lib.contains("\"| w25-sys2-vspace |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_w25_irq_kick_wedge" <
        // "r_fix_w25_sys2_vspace" < "r_fix_vmm_destroy".
        let mine = line_idx(&lib, "\"r_fix_w25_sys2_vspace\"");
        let prev = line_idx(&lib, "\"r_fix_w25_irq_kick_wedge\"");
        let next = line_idx(&lib, "\"r_fix_vmm_destroy\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| corr-w25-syncfs |" <
        // "| w25-sys2-vspace |" < "| w25-syslog-kmsg |".
        let my_row = line_idx(&lib, "\"| w25-sys2-vspace |\"");
        let prev_row = line_idx(&lib, "\"| corr-w25-syncfs |\"");
        let next_row = line_idx(&lib, "\"| w25-syslog-kmsg |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in [
            "F-SYS2-2",
            "F-SYS2-3",
            "F-SYS2-4",
            "reclaim_unregistered_vspace",
            "mark_vspace_bind_pending",
            "vspace_bind_is_pending",
            "w25-sys2-vspace",
        ] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_w25_sys2_vspace") || l.contains("w25-sys2-vspace"))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
        let ignore = std::fs::read_to_string(repo_root().join(".gitignore")).unwrap();
        for needle in [
            "!kernel/logs/fix-w25-sys2-vspace/**/*.log",
            "!kernel/logs/fix-w25-sys2-vspace/**/*.txt",
            "!kernel/logs/solo-integration/fix-w25-sys2-vspace.cmd.txt",
        ] {
            assert!(ignore.contains(needle), ".gitignore missing {needle}");
        }
    }
}
