//! KERNEL-FIX LANE -- `fix-w25-loader-spawn` (branched off
//! `origin/wave1/integration` tip
//! `459d45f82d0d94a7d0afe0f8b955307c440d2c88`): heals the seven
//! findings of the `w25-audit-loader-spawn` record lane (PR #776,
//! doc `docs/tracku/AUDIT_LOADER_SPAWN.md`, ledger rows F-LS-1..7
//! in `docs/tracku/AUDIT_FINDINGS.md`).
//!
//!   * F-LS-1 (M) -- `SYS_TCB_CONFIGURE`'s r8 cspace-root override
//!     resolved `CNode + READ` and installed the cap as the
//!     thread's whole root, bypassing `resolve_source_grantable`'s
//!     GRANT delegation gate; the decode now requires
//!     `cap.has_right(CapRights::GRANT)` on the resolved cap.
//!   * F-LS-2 (m) -- `spawn_component` consumed identity+abi only;
//!     `spec.grants`/`spec.runtime`/`spec.isolation` were dead on
//!     arrival under `create_minimal_root_cspace`. The lane takes
//!     the finding's fail-closed disposition: a declared profile
//!     this pipeline cannot install refuses the spawn via
//!     `ManifestError::DeclaredPolicyUnimplementable`
//!     (`cm-declared-policy-unimplementable`); the enforceable
//!     `spec.isolation.domain_id` is carried onto the
//!     `BootedComponent` record.
//!   * F-LS-3 (n) -- `spawn_user_process` discarded
//!     `register_vspace_record`'s return; it is now a checked
//!     `let ... else` whose refusal arm releases the minted CSpace
//!     and the PML4 frame directly.
//!   * F-LS-4 (n) -- the init spawn's post-load legs
//!     `.expect`-panicked on mid-spawn exhaustion, stranding a
//!     half-armed vspace. `spawn_user_process` now returns
//!     `Result<InitThreadIndices, &'static str>`; every arm past
//!     the vspace-record arming unwinds by incarnation via
//!     `unwind_init_spawn` (threads -> CSpace root -> destroy
//!     by incarnation), the F-LD-5 transaction-complete
//!     convention; `main.rs` holds the single documented
//!     `.expect` commit point.
//!   * F-LS-5 (n) -- the BootSet component table was logged and
//!     dropped; `BOOTED_COMPONENT_REGISTRY` + install-once
//!     `install_booted_components` + `booted_component_count` /
//!     `booted_component_by_name` / `booted_component_by_thread`
//!     make it the kernel's persistent component registry.
//!   * F-LS-6 (n) -- `SYS_TCB_SET_IPC_BUFFER` /
//!     `SYS_TCB_BIND_NOTIFICATION` resolved the cptr in the
//!     TARGET's root; both now resolve in the CALLER's root and
//!     the resolvers require `READ | WRITE | GRANT` (frame) /
//!     `READ | GRANT` (notification).
//!   * F-LS-7 (n) -- `SYS_TCB_CREATE` inherits the caller's root
//!     pair wholesale; the documented-and-pinned disposition
//!     keeps the maximal-sharing default (a fresh-root flag would
//!     reshape frozen ABI row 19's operand map), names the pair
//!     `inherited_*` at the install site, and pins the
//!     inherit-then-restrict order (r8 GRANT-gated + r10) as the
//!     door contract's restrict step.
//!
//! The audit pin's `defect_ls1..7` fns flip green on these heals;
//! its literal-anchor pin `defective_sites_verbatim_at_pin` and
//! the pinned censuses go red by construction -- expected-red
//! class, the integrator re-aims them at merge. The audit module
//! itself is untouched -- zero records-side re-aims this lane.
//!
//! Evidence: `kernel/logs/fix-w25-loader-spawn/` (own-pins log +
//! audit-module flip tail + gate receipts). Lane doc
//! `docs/tracku/FIX_W25_LOADER_SPAWN.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-loader-spawn.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_loader_spawn.rs";
    /// The lane's own records head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD.
    /// Filled by the freeze commit that follows the content
    /// commit (mega2 convention).
    const LANE_HEAD: &str = "PENDING_UNTIL_CONTENT_COMMIT";
    const BASE: &str = "459d45f82d0d94a7d0afe0f8b955307c440d2c88";
    const LANE: &str = "w25-loader-spawn";
    const SYSMOD: &str = "kernel/src/syscall/mod.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const VALIDATOR: &str = "kernel/src/component/validator.rs";
    const LOADER_MOD: &str = "kernel/src/loader/mod.rs";
    const LOADER_INV: &str = "kernel/src/loader/inventory.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_loader_spawn.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_LOADER_SPAWN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-loader-spawn.cmd.txt";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The door-arm heals drift watched `body SYS_*` members, so
    /// the lane carries the sec.13 record row + gated regen.
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    /// The granted production surfaces, in `git diff` lexical
    /// order -- the seven `kernel/src` files the heals touch.
    const PROD: &[&str] = &[
        CAPSPACE, CONSUMER, VALIDATOR, LOADER_INV, LOADER_MOD, MAIN, SCHED, SYSMOD,
    ];

    /// First line carrying `needle` (1-based).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// Occurrence count of `needle` in `text`.
    fn count(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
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

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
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

    // === F-LS-1 (M) -- the r8 cspace-root override requires the
    //     GRANT delegation right, not READ alone.

    /// The r8 decode arm gates on `CapRights::GRANT` inside the
    /// +/-600-char window the audit pin asserts, and the refused
    /// arm returns the `u64::MAX` discipline.
    #[test]
    fn fix_ls1_cspace_override_requires_grant() {
        let s = read_anchor(SYSMOD);
        let f = s
            .find("lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)")
            .expect("r8 cspace-root decode drifted");
        let w = &s[f.saturating_sub(600)..f + 600];
        assert!(
            w.contains("CapRights::GRANT"),
            "the r8 override still gates on READ only"
        );
        assert!(
            w.contains("cap.has_right(CapRights::GRANT)"),
            "the GRANT gate is not on the resolved cap"
        );
        assert!(
            w.contains("cspace-root override requires a GRANT-right CNode cap"),
            "the refusal log drifted"
        );
    }

    // === F-LS-2 (m) -- a declared-but-unimplementable policy
    //     profile refuses the spawn, fail-closed.

    /// The gate sits inside `spawn_component`'s +8000 window and
    /// returns `DeclaredPolicyUnimplementable` when the declared
    /// grant set is non-empty or a runtime/isolation declaration
    /// exceeds what Minimal implements; the error variant + its
    /// `cm-` reason are wired in validator.rs and the isolation
    /// domain lands on the BootedComponent record.
    #[test]
    fn fix_ls2_declared_policy_refuses_closed() {
        let c = read_anchor(CONSUMER);
        let f = c
            .find("fn spawn_component(")
            .expect("spawn_component drifted");
        let w = &c[f..c.len().min(f + 8_000)];
        assert!(w.contains("spec.grants"), "the gate dropped spec.grants");
        assert!(
            w.contains("ManifestError::DeclaredPolicyUnimplementable"),
            "the fail-closed refusal is missing"
        );
        assert!(
            !w.contains("Phase-6 mint leg"),
            "the dead-on-arrival stub comment survived"
        );
        let v = read_anchor(VALIDATOR);
        assert!(
            v.contains("DeclaredPolicyUnimplementable,"),
            "validator lacks the variant"
        );
        assert!(
            v.contains("cm-declared-policy-unimplementable"),
            "validator lacks the reason string"
        );
        assert!(
            c.contains("isolation_domain: spec.isolation.domain_id"),
            "the declared domain is not carried onto the record"
        );
    }

    // === F-LS-3 (n) -- the init spawn's vspace registration is
    //     checked, like the component path.

    /// The line carrying `register_vspace_record(` binds the
    /// result (the audit pin's healed-shape rule), and the
    /// refusal arm releases the minted CSpace + the PML4 frame
    /// and returns Err rather than discarding the failure.
    #[test]
    fn fix_ls3_vspace_registration_checked() {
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
            "the registration result is still discarded"
        );
        let w = &s[f..s.len().min(f + 600)];
        assert!(
            w.contains("destroy_cspace_handle(cspace_root.object_handle())")
                && w.contains("vspace record registration refused"),
            "the refused-registration arm does not release the mints"
        );
    }

    // === F-LS-4 (n) -- the init spawn is transaction-complete:
    //     mid-spawn failures unwind by incarnation and return.

    /// `spawn_user_process` returns `Result`, `unwind_init_spawn`
    /// deletes the created threads -> destroys the CSpace root ->
    /// destroys the vspace by incarnation, `map_user_stack` +
    /// `inventory::publish` report honest errors, and no
    /// `.expect` survives inside the spawn legs.
    #[test]
    fn fix_ls4_spawn_unwinds_transaction_complete() {
        let s = read_anchor(LOADER_MOD);
        assert!(
            s.contains("-> Result<InitThreadIndices, &'static str>"),
            "spawn_user_process still panics"
        );
        let f = s
            .find("fn unwind_init_spawn(")
            .expect("unwind_init_spawn missing");
        let w = &s[f..s.len().min(f + 2_500)];
        assert!(
            w.contains("delete_thread") && w.contains("destroy_vspace"),
            "the unwind misses a leg"
        );
        assert!(
            w.contains("generation") || w.contains("incarnation"),
            "the vspace teardown is not incarnation-gated"
        );
        assert!(
            !s.contains(".expect(\"Failed to allocate user stack frame\")"),
            "stack alloc leg still panics"
        );
        assert!(
            !s.contains(".expect(\"Failed to load ELF binary\")"),
            "ELF leg still panics"
        );
        assert!(
            !s.contains(".expect(\"Failed to map telemetry page\")"),
            "telemetry leg still panics"
        );
        assert!(
            !s.contains(".expect(\"Failed to create process CSpace root\")"),
            "cspace leg still panics"
        );
        let m = s
            .find("fn map_user_stack(")
            .expect("map_user_stack drifted");
        let mw = &s[m..s.len().min(m + 300)];
        assert!(
            mw.contains("Result<(), &'static str>"),
            "map_user_stack still panics"
        );
        let inv = read_anchor(LOADER_INV);
        assert!(
            inv.contains(
                "pub fn publish(vspace: &mut PageTableManager) -> Result<(), &'static str>"
            ),
            "inventory publish still panics"
        );
        let main = read_anchor(MAIN);
        assert!(
            main.contains("init spawn failed after transaction-complete unwind"),
            "the single documented commit point drifted"
        );
    }

    // === F-LS-5 (n) -- the booted component table is retained as
    //     the persistent component registry.

    /// `BOOTED_COMPONENT_REGISTRY` + install-once
    /// `install_booted_components` + the three accessors exist in
    /// consumer.rs, and the `Ok(set)` arm in main.rs installs the
    /// set and logs the counted len.
    #[test]
    fn fix_ls5_component_registry_retained() {
        let c = read_anchor(CONSUMER);
        for needle in [
            "BOOTED_COMPONENT_REGISTRY: spin::Mutex<Option<BootSet>>",
            "fn install_booted_components(",
            "fn booted_component_count(",
            "fn booted_component_by_name(",
            "fn booted_component_by_thread(",
        ] {
            assert!(c.contains(needle), "registry surface missing: {needle}");
        }
        let m = read_anchor(MAIN);
        let f = m.find("Ok(set) => {").expect("BootSet arm drifted");
        let w = &m[f..m.len().min(f + 700)];
        assert!(
            w.contains("install_booted_components"),
            "the boot arm still drops the set"
        );
        assert!(
            w.contains("set.components.len()"),
            "the count no longer comes from the retained table"
        );
    }

    // === F-LS-6 (n) -- the bind doors resolve the operand cptr
    //     in the CALLER's root under grant rights.

    /// Both dispatch arms resolve in `caller_root.id` and the
    /// space.rs resolvers require `READ | WRITE | GRANT` (frame)
    /// and `READ | GRANT` (notification).
    #[test]
    fn fix_ls6_bindings_resolve_in_caller_root() {
        let s = read_anchor(SYSMOD);
        assert!(
            s.contains("resolve_ipc_buffer_frame(caller_root.id, frame.rsi)"),
            "ipc buffer still resolves in the target root"
        );
        assert!(
            s.contains("resolve_bound_notification(caller_root.id, frame.rsi)"),
            "notification still resolves in the target root"
        );
        assert!(
            !s.contains("resolve_ipc_buffer_frame(target_root.id"),
            "target-root frame resolve survives"
        );
        assert!(
            !s.contains("resolve_bound_notification(target_root.id"),
            "target-root notification resolve survives"
        );
        let sp = read_anchor(CAPSPACE);
        assert!(
            sp.contains("IPC buffer frame requires READ | WRITE | GRANT"),
            "the frame resolver's grant gate is missing"
        );
        assert!(
            sp.contains("bound notification requires READ | GRANT"),
            "the notification resolver's grant gate is missing"
        );
    }

    // === F-LS-7 (n) -- documented-and-pinned maximal-sharing
    //     default: the callee names the pair `inherited_*`.

    /// The `create_managed_user_thread` signature + body carry
    /// `inherited_cspace`/`inherited_vspace` (no `cspace_root`
    /// inside the audit's +3000 window) and the doc comment pins
    /// the inherit-then-restrict door contract.
    #[test]
    fn fix_ls7_inherited_roots_documented() {
        let s = read_anchor(SCHED);
        let f = s
            .find("fn create_managed_user_thread(")
            .expect("create_managed_user_thread drifted");
        let w = &s[f..s.len().min(f + 3_000)];
        assert!(
            !w.contains("cspace_root"),
            "the wholesale-inherit param name survived"
        );
        assert!(
            w.contains("inherited_cspace: Capability")
                && w.contains("inherited_vspace: PhysAddr")
                && w.contains("tcb.set_cspace(inherited_cspace)"),
            "the inherited_* provenance rename is incomplete"
        );
        let doc_start = s[..f].rfind("///").map(|i| i).unwrap_or(f);
        let doc = &s[doc_start..f];
        assert!(
            doc.contains("F-LS-7") && doc.contains("mandatory restrict step"),
            "the documented disposition is not pinned on the callee"
        );
    }

    /// The audit pin is byte-untouched (its `defect_ls*` fns +
    /// literal anchors all still present) and every defect pin's
    /// flip condition holds on the live source.
    #[test]
    fn fix_audit_pin_untouched_and_flips() {
        let pin = read_anchor(AUDIT_PIN);
        for needle in [
            "fn defect_ls1_configure_root_override_needs_read_only",
            "fn defect_ls2_declared_grants_never_minted",
            "fn defect_ls3_init_vspace_registration_discarded",
            "fn defect_ls4_init_spawn_expect_panics",
            "fn defect_ls5_bootset_discarded",
            "fn defect_ls6_ipc_buffer_resolves_in_target_root",
            "fn defect_ls7_create_inherits_parent_roots",
            "lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)",
            "resolve_ipc_buffer_frame(target_root.id, frame.rsi)",
            "The Phase-6 mint leg consumes",
            ".expect(\"Failed to allocate user stack frame\")",
        ] {
            assert!(pin.contains(needle), "audit pin drifted: {needle}");
        }
        // F-LS-1 flip: the audit's own window check is green on
        // the live text.
        let s = read_anchor(SYSMOD);
        let f = s
            .find("lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)")
            .expect("r8 decode drifted");
        let w = &s[f.saturating_sub(600)..f + 600];
        assert!(w.contains("CapRights::GRANT"), "F-LS-1 flip did not land");
        // F-LS-2 flip: spec.grants consumed, stub comment gone.
        let c = read_anchor(CONSUMER);
        let f = c.find("fn spawn_component(").expect("spawn drifted");
        let w = &c[f..c.len().min(f + 8_000)];
        assert!(
            w.contains("spec.grants") && !w.contains("Phase-6 mint leg"),
            "F-LS-2 flip did not land"
        );
        // F-LS-3 flip: the call line binds the result.
        let l = read_anchor(LOADER_MOD);
        let f = l
            .find("crate::mm::vmm::register_vspace_record(")
            .expect("register call drifted");
        let ls = l[..f].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let le = l[f..].find('\n').map(|i| f + i).unwrap_or(l.len());
        let line = &l[ls..le];
        assert!(
            line.trim_start().starts_with("let ")
                || line.trim_start().starts_with("if ")
                || line.trim_start().starts_with("match "),
            "F-LS-3 flip did not land"
        );
        // F-LS-4 flip: the stack-alloc expect is gone.
        assert!(
            !l.contains(".expect(\"Failed to allocate user stack frame\")"),
            "F-LS-4 flip did not land"
        );
        // F-LS-5 flip: the audit's own window check is green.
        let m = read_anchor(MAIN);
        let f = m.find("Ok(set) => {").expect("BootSet arm drifted");
        let w = &m[f..m.len().min(f + 400)];
        assert!(
            !w.contains("[CM] booted {} component(s)")
                || w.contains("set.") && !w.contains("set.len()"),
            "F-LS-5 flip did not land"
        );
        // F-LS-6 flip: caller-root resolution in the +120 window.
        let f = s
            .find("resolve_ipc_buffer_frame(")
            .expect("ipc buffer resolve drifted");
        let w = &s[f..s.len().min(f + 120)];
        assert!(!w.contains("target_root.id"), "F-LS-6 flip did not land");
        // F-LS-7 flip: no cspace_root inside the +3000 window.
        let sc = read_anchor(SCHED);
        let f = sc
            .find("fn create_managed_user_thread(")
            .expect("create_managed_user_thread drifted");
        let w = &sc[f..sc.len().min(f + 3_000)];
        assert!(!w.contains("cspace_root"), "F-LS-7 flip did not land");
    }

    /// The ledger rows keep the recorded state: each F-LS row
    /// names this lane and stays OPEN (the integrator flips the
    /// status cell at merge, so the live rows assert the
    /// pre-merge state). The lane doc dispositions each finding;
    /// the TRACK-U row carries branch + finding ids.
    #[test]
    fn fix_findings_verbatim() {
        let audit = read_anchor(AUDIT);
        for id in [
            "F-LS-1", "F-LS-2", "F-LS-3", "F-LS-4", "F-LS-5", "F-LS-6", "F-LS-7",
        ] {
            let row = audit
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row missing"));
            assert!(
                row.contains("fix-w25-loader-spawn"),
                "{id} row lost the lane"
            );
            assert!(row.contains("| OPEN |"), "{id} row lost the OPEN cell");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-LS-1",
            "F-LS-2",
            "F-LS-3",
            "F-LS-4",
            "F-LS-5",
            "F-LS-6",
            "F-LS-7",
            "fix-w25-loader-spawn",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-loader-spawn |"))
            .unwrap_or_else(|| panic!("TRACK-U lost the lane row"));
        assert!(row.contains("fix/w25-loader-spawn"), "row lost the branch");
        assert!(row.contains("F-LS-"), "row lost the findings");
    }

    /// kernel/src delta == exactly the eight granted files;
    /// nothing else under kernel/src moved.
    #[test]
    fn fix_scope_grant_confined() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let kern = diff_names(&["kernel/src"]);
        let expected: Vec<String> = PROD.iter().map(|s| s.to_string()).collect();
        assert_eq!(
            kern, expected,
            "kernel/src touched outside the loader/spawn grant: {kern:?}"
        );
    }

    /// The declared file set inside the lane window: the eight
    /// production sites + the freeze doc + manifest (the door-arm
    /// heals drift watched `body SYS_*` members) + this pin +
    /// lib.rs + tracker + lane doc + findings ledger + .gitignore
    /// only -- sidecar + evidence land above LANE_HEAD by
    /// convention.
    #[test]
    fn fix_declared_files_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let all = diff_names(&["."]);
        let allowed = |p: &str| {
            p == SELF_RS
                || p == LIB_RS
                || p == TRACKER
                || p == LANE_DOC
                || p == AUDIT
                || p == FREEZE_DOC
                || p == MANIFEST
                || p == ".gitignore"
                || PROD.contains(&p)
        };
        for p in &all {
            assert!(allowed(p), "undeclared lane file: {p}");
        }
    }

    /// lib.rs admits (sorted MODS + sorted ROWS + END decl with
    /// the successor_admits hatch), the TRACK-U END row, lane doc
    /// presence, and US-ASCII on every authored surface.
    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-loader-spawn |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-loader-spawn |"))
            .unwrap_or("");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_loader_spawn;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_loader_spawn;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_loader_spawn\""), "MODS admit");
        assert!(lib.contains("\"| w25-loader-spawn |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_w25_loader" <
        // "r_fix_w25_loader_spawn" < "r_fix_w25_tlb_liveness".
        assert!(
            "r_fix_w25_loader" < "r_fix_w25_loader_spawn"
                && "r_fix_w25_loader_spawn" < "r_fix_w25_tlb_liveness",
            "MODS seat unsorted"
        );
        // Sorted ROWS seat: "| w25-loader-rev |" <
        // "| w25-loader-spawn |" < "| w25-madvise |".
        assert!(
            "| w25-loader-rev |" < "| w25-loader-spawn |"
                && "| w25-loader-spawn |" < "| w25-madvise |",
            "ROWS seat unsorted"
        );
        let mods_pos = lib.find("\"r_fix_w25_loader_spawn\"").expect("MODS entry");
        assert!(
            lib.find("\"r_fix_w25_loader\"").expect("loader MODS") < mods_pos
                && mods_pos < lib.find("\"r_fix_w25_tlb_liveness\"").expect("tlb MODS"),
            "MODS seat is not between r_fix_w25_loader and r_fix_w25_tlb_liveness"
        );
        let rows_pos = lib.find("\"| w25-loader-spawn |\"").expect("ROWS entry");
        assert!(
            lib.find("\"| w25-loader-rev |\"").expect("loader-rev ROWS") < rows_pos
                && rows_pos < lib.find("\"| w25-madvise |\"").expect("madvise ROWS"),
            "ROWS seat is not between w25-loader-rev and w25-madvise"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("fix-w25-loader-spawn"), "lane doc marker");
        for p in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(p);
        }
    }
}
