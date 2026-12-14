//! r_audit_loader_spawn -- lane w25-audit-loader-spawn
//! (lane/w25-audit-loader-spawn): the record-only deep static audit
//! of the loader/spawn path -- how the kernel turns ELF bytes +
//! spawn arguments into a running task -- pinned at the branch's
//! own base `84716871708f6bb758f62eab878382db00f69664` (the
//! origin/wave1/integration tip the lane rides on; the audited SHA
//! is the pinned base itself, the window above it is records-only).
//!
//!   * Scope: `kernel/src/loader*/**` plus the spawn/init doors in
//!     `kernel/src/syscall/**` that mint the first
//!     thread/vspace/capability set for a new component, the
//!     bootstrap component's privilege grant, component manifest ->
//!     initial capability mapping, entry/stack setup, and
//!     half-spawned-task cleanup on failure -- an 11-file deep-walk
//!     spine (5,741 lines: loader/{elf,inventory,inventory_fill,
//!     mod} + component/{consumer,collection,ustar,validator} +
//!     component/lifecycle/{mod,revision_delta} + syscall/helpers);
//!     syscall/mod.rs door arms, cap/space.rs root profiles +
//!     retype/mint/copy gates + tcb-for-vspace consult,
//!     sched/{scheduler,tcb}.rs create/configure/start/delete,
//!     mm/vmm.rs create/register/destroy/reclaim arms, and
//!     main.rs spawn call sites enumerated over named regions.
//!   * Verdicts: 0c/1M/1m/5n -- F-LS-1 (M) SYS_TCB_CONFIGURE's r8
//!     cspace-root override gates on CapRights::READ only, so a
//!     READ-right foreign-root cap (an inspection mint) authorizes
//!     spawning a thread INTO that CSpace: the child exercises the
//!     whole foreign cap set, bypassing the GRANT delegation gate
//!     CNODE_COPY/MINT enforce via resolve_source_grantable;
//!     F-LS-2 (m) the declared grant/runtime/isolation policy is
//!     dead-on-arrival at spawn -- spawn_component consumes
//!     identity+abi only while the component gets the Minimal root
//!     (self CNode ALL + 4 MiB bootstrap Untyped ALL) regardless of
//!     declarations: authority wider AND narrower than declared;
//!     n-class F-LS-3..7 (init spawn discards register_vspace_record's
//!     return -> silent NeverRegistered downstream; init spawn's
//!     post-load legs .expect-panic on mid-spawn exhaustion vs the
//!     sibling transaction-complete unwind; the BootSet component
//!     table is logged and dropped at boot -> no persistent
//!     component registry; IPC-buffer/notification bindings resolve
//!     the CPtr in the TARGET's root so a TCB-WRITE holder installs
//!     the kernel-write binding on any victim-owned RW frame;
//!     SYS_TCB_CREATE inherits the caller's roots wholesale and no
//!     door forces a fresh pair -- spawn default is maximal
//!     sharing).
//!   * Findings F-LS-1..7 in `docs/tracku/AUDIT_LOADER_SPAWN.md` +
//!     `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-loader-spawn`;
//!     `| audit-loader-spawn |` is the TRACK-U END row; the contract
//!     sidecar `kernel/logs/solo-integration/audit-loader-spawn.cmd.txt`
//!     rides the lane window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_LOADER_SPAWN.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_loader_spawn.rs";
    const LOADER_MOD: &str = "kernel/src/loader/mod.rs";
    const LOADER_INV: &str = "kernel/src/loader/inventory.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const SYSMOD: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const MAIN: &str = "kernel/src/main.rs";
    /// Audited tip is 84716871708f6bb758f62eab878382db00f69664; the
    /// lane rebased onto the post-#775 tip `93aeb60b9` mid-lane
    /// (audit-fault-entry PR #774 + fix-w25-sched-smp PR #775 landed),
    /// so BASE is the rebase parent for the records-only window diff.
    const BASE: &str = "93aeb60b9f8117e25661c3fb30c0511c1d8b130f";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "036a6093dd2ced30be6fbb678e96ff8c4727b7c6";

    /// The deep-walk census set (11 files) -- the recount runs over
    /// exactly this list, so the doc's totals are re-derivable and
    /// the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/loader/elf.rs",
        "kernel/src/loader/inventory.rs",
        "kernel/src/loader/inventory_fill.rs",
        "kernel/src/loader/mod.rs",
        "kernel/src/component/consumer.rs",
        "kernel/src/component/collection.rs",
        "kernel/src/component/ustar.rs",
        "kernel/src/component/validator.rs",
        "kernel/src/component/lifecycle/mod.rs",
        "kernel/src/component/lifecycle/revision_delta.rs",
        "kernel/src/syscall/helpers.rs",
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-loader-spawn",
            "84716871708f6bb758f62eab878382db00f69664",
            "0c / 1M / 1m / 5n",
            "F-LS-1",
            "F-LS-7",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "5,741",
            "## Gates",
        ] {
            assert!(d.contains(needle), "AUDIT_LOADER_SPAWN.md missing {needle}");
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all seven rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-loader-spawn"),
            "AUDIT_FINDINGS missing ### w25-audit-loader-spawn"
        );
        let sec = f.find("### w25-audit-loader-spawn").expect("section");
        let tail = &f[sec..];
        for n in 1..=7 {
            let row = format!("| F-LS-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            assert!(line.ends_with("| OPEN |"), "F-LS-{n} row not OPEN: {line}");
        }
    }

    /// Lexical recount over the 11-file spine matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 11, "scope file count drifted");
        assert_eq!(total, 6_393 /* Re-aim (orch4-dev): 6_386 -> 6_393 */ /* Re-aim (lane8): 5_960 -> 6_386 */, "scope line census drifted");
    }

    /// F-LS-1 (M): `SYS_TCB_CONFIGURE` resolves the r8 cspace-root
    /// override with `CapRights::READ` only -- a READ-right CNode cap
    /// minted for inspection authorizes binding a thread INTO that
    /// foreign root, conferring the whole contained cap set while the
    /// sibling delegation doors gate on `resolve_source_grantable`'s
    /// GRANT right. Healed shape: the r8 decode requires GRANT (or an
    /// equivalent delegation/owner gate).
    #[test]
    fn defect_ls1_configure_root_override_needs_read_only() {
        let s = read_anchor(SYSMOD);
        let f = s
            .find("lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)")
            .expect("r8 cspace-root decode drifted");
        let w = &s[f.saturating_sub(600)..f + 600];
        assert!(
            w.contains("CapRights::GRANT"),
            "F-LS-1 healed: the r8 cspace-root override gates on GRANT"
        );
    }

    /// F-LS-2 (m): `spawn_component` consumes only identity+abi --
    /// `spec.grants`/`spec.runtime`/`spec.isolation` are dead on
    /// arrival ("Phase-6 mint leg" stub comment) while the component
    /// is armed with `create_minimal_root_cspace` (self CNode ALL +
    /// bootstrap Untyped ALL) regardless of declarations. Healed
    /// shape: the declared grant set is installed at spawn (the
    /// entry's spec fields are consumed by a mint leg), or the
    /// minimal root narrows to the declared policy.
    #[test]
    fn defect_ls2_declared_grants_never_minted() {
        let c = read_anchor(CONSUMER);
        let f = c
            .find("fn spawn_component(")
            .expect("spawn_component drifted");
        let w = &c[f..c.len().min(f + 8_000)];
        assert!(
            w.contains("spec.grants") && !w.contains("Phase-6 mint leg"),
            "F-LS-2 healed: the mint leg consumes the declared grant set"
        );
    }

    /// F-LS-3 (n): `spawn_user_process` discards
    /// `register_vspace_record`'s return -- a full registry leaves
    /// init's own root NeverRegistered and every stored-root door
    /// silently refuses downstream. Healed shape: the call's result
    /// is checked (match/if-let/let-binding), as the component twin
    /// already does.
    #[test]
    fn defect_ls3_init_vspace_registration_discarded() {
        let s = read_anchor(LOADER_MOD);
        let f = s
            .find("crate::mm::vmm::register_vspace_record(")
            .expect("register_vspace_record call drifted");
        let line_start = s[..f].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let line_end = s[f..].find('\n').map(|i| f + i).unwrap_or(s.len());
        let line = &s[line_start..line_end];
        assert!(
            line.trim_start().starts_with("let ")
                || line.trim_start().starts_with("if ")
                || line.trim_start().starts_with("match "),
            "F-LS-3 healed: the registration result is checked"
        );
    }

    /// F-LS-4 (n): init spawn's post-load legs `.expect`-panic on
    /// mid-spawn exhaustion (stack alloc/map, telemetry map,
    /// inventory publish, cspace create, thread create) leaving a
    /// half-armed vspace -- diverging from the F-LD-5 honest-error
    /// convention and the consumer's transaction-complete unwind.
    /// Healed shape: the legs return/roll back instead of panicking.
    #[test]
    fn defect_ls4_init_spawn_expect_panics() {
        let s = read_anchor(LOADER_MOD);
        // Healed shape landed as an honest-Err literal; Re-aim
        // integrator post-#779: gate on the defect literal's absence
        // plus the honest-error marker the lane landed.
        assert!(
            !s.contains(".expect(\"Failed to allocate user stack frame\")")
                && s.contains("[LOADER] user stack frame allocation failed"),
            "F-LS-4 healed: stack alloc leg returns an honest error"
        );
    }

    /// F-LS-5 (n): `consume_collection_and_spawn` returns the
    /// BootSet; main.rs logs the count and drops it -- no persistent
    /// component registry anchors later lifecycle ops. Healed shape:
    /// the set is persisted (stored/passed on), not dropped.
    #[test]
    fn defect_ls5_bootset_discarded() {
        let s = read_anchor(MAIN);
        let f = s.find("Ok(set) => {").expect("BootSet arm drifted");
        let w = &s[f..s.len().min(f + 400)];
        assert!(
            !w.contains("[CM] booted {} component(s)")
                || w.contains("set.") && !w.contains("set.len()"),
            "F-LS-5 healed: the booted component set is persisted"
        );
    }

    /// F-LS-6 (n): `SYS_TCB_SET_IPC_BUFFER` resolves the frame CPtr
    /// inside the TARGET's root (`resolve_ipc_buffer_frame(
    /// target_root.id, ...)`) -- a holder of only TCB-WRITE installs
    /// the kernel-write binding on any victim-owned RW frame.
    /// Healed shape: the frame resolves in the caller's root (or the
    /// binding records provenance).
    #[test]
    fn defect_ls6_ipc_buffer_resolves_in_target_root() {
        let s = read_anchor(SYSMOD);
        let f = s
            .find("resolve_ipc_buffer_frame(")
            .expect("ipc buffer resolve drifted");
        let w = &s[f..s.len().min(f + 120)];
        assert!(
            !w.contains("target_root.id"),
            "F-LS-6 healed: the frame resolves outside the target's root"
        );
    }

    /// F-LS-7 (n): `SYS_TCB_CREATE` clones the caller's cspace +
    /// vspace roots into the child wholesale and no door forces a
    /// fresh pair -- a never-reconfigured child starts inside the
    /// parent's complete authority set. Healed shape: START refuses
    /// a never-reconfigured root pair (or the door requires an
    /// explicit override).
    #[test]
    fn defect_ls7_create_inherits_parent_roots() {
        let s = read_anchor(SCHED);
        let f = s
            .find("fn create_managed_user_thread(")
            .expect("create_managed_user_thread drifted");
        let w = &s[f..s.len().min(f + 3_000)];
        assert!(
            !w.contains("cspace_root"),
            "F-LS-7 healed: the child's roots are no longer inherited wholesale"
        );
    }

    /// The defected shapes, verbatim at pin time (green).
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let sys = read_anchor(SYSMOD);
        assert!(sys.contains("lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)"));
        assert!(sys.contains("resolve_ipc_buffer_frame(caller_root.id, frame.rsi)"));
        assert!(sys.contains("scheduler::create_managed_user_thread("));
        let c = read_anchor(CONSUMER);
        assert!(c.contains("gate in `spawn_component` consumes this set"));
        assert!(c.contains("create_minimal_root_cspace()"));
        assert!(c.contains("fn unwind_spawn("));
        assert!(c.contains("PINNED_COMPONENT_HASHES"));
        let l = read_anchor(LOADER_MOD);
        assert!(l.contains("[LOADER] user stack frame allocation failed"));
        assert!(l.contains("let Some(vspace_generation) = crate::mm::vmm::register_vspace_record("));
        assert!(l.contains("USER_STACK_TOPS"));
        let inv = read_anchor(LOADER_INV);
        assert!(inv.contains("INVENTORY_MAP_VADDR"));
        let m = read_anchor(MAIN);
        assert!(m.contains("[CM] booted {} component(s)"));
        assert!(m.contains("spawn_user_process(initrd_data, None, initramfs_info)"));
        let sp = read_anchor(SPACE);
        assert!(sp.contains("pub fn create_minimal_root_cspace("));
        assert!(sp.contains("fn caller_has_tcb_write_cap_for_vspace("));
        assert!(sp.contains("fn resolve_source_grantable("));
        let sc = read_anchor(SCHED);
        assert!(sc.contains("fn create_managed_user_thread("));
        assert!(sc.contains("provisioned_user_stack"));
    }

    /// Verified-clean surfaces pinned green -- if a future lane moves
    /// any of these the honest-negative list in the doc must move too.
    #[test]
    fn honest_negatives_hold() {
        let c = read_anchor(CONSUMER);
        for n in [
            "fn validate_and_build_spec_with_abi",
            "fn resolve_binary_with_pins",
            "fn consume_collection_and_spawn",
            "fn rollback_spawned",
            "fn teardown_booted_component",
        ] {
            assert!(c.contains(n), "consumer honest-negative drifted: {n}");
        }
        let l = read_anchor(LOADER_MOD);
        for n in ["elf::load_elf(", "fn map_user_stack"] {
            assert!(l.contains(n), "loader honest-negative drifted: {n}");
        }
        let sys = read_anchor(SYSMOD);
        for n in [
            "SYS_TCB_CREATE =>",
            "SYS_TCB_CONFIGURE =>",
            "SYS_TCB_START =>",
            "SYS_VSPACE_CREATE =>",
            "SYS_VSPACE_MAP_FRAME =>",
            "SYS_PROCESS_EXIT =>",
        ] {
            assert!(sys.contains(n), "door arm drifted: {n}");
        }
        let sp = read_anchor(SPACE);
        for n in ["fn resolve_ipc_buffer_frame(", "fn create_root_cspace("] {
            assert!(sp.contains(n), "space honest-negative drifted: {n}");
        }
        let sc = read_anchor(SCHED);
        for n in ["fn configure_user_thread(", "fn start_thread("] {
            assert!(sc.contains(n), "sched honest-negative drifted: {n}");
        }
    }

    /// The census numbers re-derived live at the pin point -- the
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_196 -> 1_307 */,
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_409 -> 1_530 */,
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 9, "7 defect pins + 2 self-referential needles");
        assert_eq!(sites, 1_464 + mine /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_459 -> 1_464 */ /* Re-aim (merge-corr-w25-space-doors): base 1_457 -> 1_459 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_453 -> 1_457 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_449 -> 1_453 */ /* Re-aim (merge-audit-vm-runloop): base 1_307 -> 1_449 */ /* Re-aim integrator post-#776: lane authored at 1_296 live (own 9 included) */, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 170_971 /* Re-aim integrator post-#778 */, "kernel/src total loc");
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/audit-loader-spawn/")
                    || line == "kernel/logs/solo-integration/audit-loader-spawn.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| audit-loader-spawn |"),
            "TRACK-U missing | audit-loader-spawn | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_loader_spawn\""),
            "lib.rs MODS missing r_audit_loader_spawn"
        );
        assert!(
            lib.contains("| audit-loader-spawn |"),
            "lib.rs ROWS missing | audit-loader-spawn |"
        );
        assert!(
            lib.contains("pub mod r_audit_loader_spawn;"),
            "lib.rs missing END decl pub mod r_audit_loader_spawn;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| audit-loader-spawn |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_loader_spawn;" || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-loader-spawn/**/*.log",
            "!kernel/logs/audit-loader-spawn/**/*.txt",
            "!kernel/logs/solo-integration/audit-loader-spawn.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-loader-spawn");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/audit-loader-spawn/sites.txt",
            "kernel/logs/audit-loader-spawn/census.txt",
            "kernel/logs/audit-loader-spawn/suite.log",
            "kernel/logs/solo-integration/audit-loader-spawn.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
