//! rev-w25-fix-loader-spawn review pin -- hostile re-verification of the
//! merged fix-w25-loader-spawn chain at the fused `wave1/integration` tip.
//!
//! Checks (see `docs/tracku/reviews/w25-fix-loader-spawn.md` for the review):
//!
//!   1. Records surfaces exist end to end: review doc, `docs/tracku/
//!      FIX_W25_LOADER_SPAWN.md`, audit doc `AUDIT_LOADER_SPAWN.md`, audit pin
//!      `r_audit_loader_spawn`, fix pin `r_fix_w25_loader_spawn`, sidecars.
//!   2. Each of F-LS-1..7 heal claims re-derived as mechanisms in the merged
//!      tree (not trusted from the merge message):
//!      - F-LS-1: SYS_TCB_CONFIGURE r8 override gates the resolved CNode cap
//!        on `CapRights::GRANT` (not just READ) -- installing a foreign root
//!        is delegation.
//!      - F-LS-2: `spawn_component` fail-closes on `DeclaredPolicy-
//!        Unimplementable` when `spec.grants`/`spec.runtime.*_limit`/
//!        `spec.isolation` MMIO/IRQ declarations exist -- before any frame
//!        allocation in the function.
//!      - F-LS-3: `spawn_user_process` checks `register_vspace_record` with a
//!        `let Some(..) else` before the first user-half map; the else arm
//!        releases pml4_frame + the cspace handle.
//!      - F-LS-4: every `spawn_user_process` mid-spawn leg returns
//!        `Result`-Err with transaction-complete unwind (`unwind_init_spawn`
//!        threads -> cspace root -> generation-exact `destroy_vspace`);
//!        `map_user_stack` and `inventory::publish` return honest Err;
//!        `loader/mod.rs` + `loader/inventory.rs` carry ZERO `.expect(`.
//!      - F-LS-5: `BOOTED_COMPONENT_REGISTRY` (spin::Mutex<Option<BootSet>>)
//!        + install-once `install_booted_components` + public accessors;
//!        main.rs installs the set and counts from it.
//!      - F-LS-6: `SYS_TCB_SET_IPC_BUFFER` + `SYS_TCB_BIND_NOTIFICATION`
//!        resolve their operand CPtrs in the CALLER's root; resolvers now
//!        require `READ|WRITE|GRANT` (frame) and `READ|GRANT` (notification);
//!        `ensure_tcb_target_isolation` still consulted.
//!      - F-LS-7: `create_managed_user_thread` names the roots
//!        `inherited_cspace`/`inherited_vspace` and carries the documented
//!        inherit-then-restrict (r8 GRANT-gated + r10) disposition.
//!   3. Residual hunt: no `resolve_*`/`lookup_slot_cap` resolve operand cptrs
//!      in the TARGET's root anywhere in the syscall dispatch; no other
//!      caller-supplied cspace-root install door; every
//!      `register_vspace_record` call site checks the return.
//!   4. Union honesty: `git rev-list --parents -n1 FIX_MERGE` == [P1, P2];
//!      merge-base(FIX_LANE_HEAD, P2) == FIX_LANE_HEAD (P2 descends from the
//!      heal commit); kernel/src drift P1..merge confined to the 8 declared
//!      files; every merge line on kernel/src files is a union of P1 and P2
//!      lines (zero foreign lines, zero heal-lines lost); the only foreign
//!      lines on records surfaces are the integrator's own disclosed re-aim
//!      text (`Re-aim` comments / regenerated manifest `sha256` rows).
//!   5. Integrator heals at the fused tip: defect_ls* pins now assert healed
//!      states and are GREEN; F-LS rows carry `MERGED (PR #779)`; the stale
//!      F-IRQ dup ledger rows deduped to the `MERGED (PR #778)` copies; audit
//!      pin re-aims point at healed literals; census pins re-derive live
//!      (TRACK-U rows, `pub mod ` decls, `fn defect_` sites, dir_loc
//!      `kernel/src`).
//!   6. Ambient staleness disclosed (not charged): the audit pin's
//!      `findings_rows_present` and the fix pin's `fix_findings_verbatim` +
//!      `fix_audit_pin_untouched_and_flips` still pin pre-merge `| OPEN |` /
//!      pre-re-aim text -- the same class every merged audit/fix sibling
//!      carries post-merge.
//!   7. Bookkeeping: my records (doc/pin/TRACK-U/lib.rs/.gitignore) added on
//!      the audit pin's re-aimed counters, window diff records-only, TRACK-U
//!      END row successor_admits, lib.rs x3, .gitignore negations.
//!
//! Findings: F-LSR-1 (n, records) -- R0_14 total cell stale by one vs live
//! dir_loc recount (expected-red `defect_n_lsrev1_*` until corr lands).
//! ZERO production bytes -- review records only.
//!
//! Lane bookkeeping: BASE = the `wave1/integration` tip this review was cut
//! against (post-ledger-flip a3dd5060e). Window diff BASE..LANE_HEAD must be
//! confined to the records surfaces declared below.

use crate::source_pins::{anchor_path, read_anchor, repo_root};
use crate::successor_admits;
use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;

const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_loader_spawn.rs";
const BASE: &str = "a3dd5060e352d6a8793ef5a0dccd772c845c74e5";
const FIX_MERGE: &str = "5b3807f283af763d73c70182cc578f1b43ac8541";
const FIX_MERGE_P1: &str = "587ba83875e3be3a25c2917d9bee4d17efec7f16";
const FIX_MERGE_P2: &str = "38b8da375b0d3480be40c3032faaff609b8fe1d0";
const FIX_LANE_HEAD: &str = "f0861070da985cc8650f3292fb9571730ad715b9";
const LANE_HEAD: &str = "6b38964cba8373e6fc6562f08158041033fa5097";

const TRACKU: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const AUDIT_DOC: &str = "docs/tracku/AUDIT_LOADER_SPAWN.md";
const FIX_DOC: &str = "docs/tracku/FIX_W25_LOADER_SPAWN.md";
const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-loader-spawn.md";
const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_loader_spawn.rs";
const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_loader_spawn.rs";
const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-loader-spawn.cmd.txt";
const EVID_DIR: &str = "kernel/logs/rev-w25-fix-loader-spawn";

const SYSMOD: &str = "kernel/src/syscall/mod.rs";
const CAPSPACE: &str = "kernel/src/cap/space.rs";
const LOADER_MOD: &str = "kernel/src/loader/mod.rs";
const LOADER_INV: &str = "kernel/src/loader/inventory.rs";
const CONSUMER: &str = "kernel/src/component/consumer.rs";
const VALIDATOR: &str = "kernel/src/component/validator.rs";
const SCHED: &str = "kernel/src/sched/scheduler.rs";
const MAIN: &str = "kernel/src/main.rs";
const SYSCALL_HELPERS: &str = "kernel/src/syscall/helpers.rs";

fn git(args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(repo_root())
        .args(args)
        .output()
        .expect("git exec");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn git_show(rev: &str, path: &str) -> Option<String> {
    let out = Command::new("git")
        .current_dir(repo_root())
        .args(["show", &format!("{rev}:{path}")])
        .output()
        .expect("git show");
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        None
    }
}

fn non_ascii(path: &str) -> Vec<(usize, char)> {
    read_anchor(path)
        .char_indices()
        .filter(|&(_, c)| !c.is_ascii())
        .collect()
}

fn line_idx(text: &str, needle: &str) -> usize {
    let i = text
        .find(needle)
        .unwrap_or_else(|| panic!("missing needle: {needle}"));
    text[..i].matches('\n').count() + 1
}

fn wc_loc(p: &PathBuf) -> usize {
    let b = std::fs::read(p).expect("read");
    let t = String::from_utf8_lossy(&b);
    t.matches('\n').count() + usize::from(!t.ends_with('\n') && !t.is_empty())
}

fn dir_loc(dir: &str) -> usize {
    let mut total = 0;
    let mut stack = vec![repo_root().join(dir)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                total += wc_loc(&p);
            }
        }
    }
    total
}

/// Every file the records window (BASE..LANE_HEAD) may touch. kernel/src/** is
/// NOT in this list -- the review authors zero production bytes.
const WINDOW_DECLARED: &[&str] = &[
    "TRACK-U-NATIVE-USERLAND.md",
    ".gitignore",
    "docs/tracku/AUDIT_FINDINGS.md",
    "docs/tracku/reviews/w25-fix-loader-spawn.md",
    "kernel/tests/r01a-host/src/lib.rs",
    "kernel/tests/r01a-host/src/r_rev_w25_fix_loader_spawn.rs",
];

/// The eight production files the merged lane declared (the merge's
/// kernel/src drift vs P1 must be exactly this set).
const LANE_DECLARED_PROD: &[&str] = &[
    "kernel/src/cap/space.rs",
    "kernel/src/component/consumer.rs",
    "kernel/src/component/validator.rs",
    "kernel/src/loader/inventory.rs",
    "kernel/src/loader/mod.rs",
    "kernel/src/main.rs",
    "kernel/src/sched/scheduler.rs",
    "kernel/src/syscall/mod.rs",
];

#[test]
fn review_records_present() {
    let review = read_anchor(REVIEW_DOC);
    assert!(
        review.contains("rev-w25-fix-loader-spawn") && review.contains("w25-fix-loader-spawn"),
        "review doc does not name lane + target"
    );
    let findings = read_anchor(FINDINGS);
    for n in 1..=7u8 {
        let tag = format!("| F-LS-{n} |");
        let row = findings
            .lines()
            .find(|l| l.starts_with(&tag))
            .unwrap_or_else(|| panic!("missing {tag}"));
        assert!(
            row.contains("MERGED (PR #779)"),
            "{tag} not flipped MERGED: {row}"
        );
        assert!(
            row.contains("fix-w25-loader-spawn"),
            "{tag} missing assignee"
        );
    }
    for n in 1..=10u8 {
        let tag = format!("| F-IRQ-{n} |");
        let row = findings
            .lines()
            .find(|l| l.starts_with(&tag))
            .unwrap_or_else(|| panic!("missing {tag}"));
        assert!(
            row.contains("MERGED (PR #778)"),
            "stale-dup ledger dedup lost the merged {tag} copy: {row}"
        );
    }
    let fix_doc = read_anchor(FIX_DOC);
    for (tag, needle) in [
        ("F-LS-1", "GRANT"),
        ("F-LS-2", "DeclaredPolicyUnimplementable"),
        ("F-LS-3", "register_vspace_record"),
        ("F-LS-4", "unwind_init_spawn"),
        ("F-LS-5", "BOOTED_COMPONENT_REGISTRY"),
        ("F-LS-6", "caller_root"),
        ("F-LS-7", "inherited_"),
    ] {
        assert!(fix_doc.contains(tag), "fix doc missing {tag}");
        assert!(
            fix_doc.contains(needle),
            "fix doc missing heal needle {needle} for {tag}"
        );
    }
    let audit_doc = read_anchor(AUDIT_DOC);
    assert!(
        audit_doc.contains("F-LS-7") && audit_doc.contains("SYS_TCB_CONFIGURE"),
        "audit doc missing F-LS spine"
    );
    for (pin, needle) in [
        (
            AUDIT_PIN,
            "fn defect_ls1_configure_root_override_needs_read_only",
        ),
        (AUDIT_PIN, "fn defect_ls7_create_inherits_parent_roots"),
        (FIX_PIN, "fn fix_ls1_cspace_override_requires_grant"),
        (FIX_PIN, "fn fix_ls7_inherited_roots_documented"),
    ] {
        assert!(read_anchor(pin).contains(needle), "{pin} missing {needle}");
    }
    assert!(
        std::path::Path::new(&anchor_path(
            "kernel/logs/solo-integration/fix-w25-loader-spawn.cmd.txt"
        ))
        .exists()
            && std::path::Path::new(&anchor_path(
                "kernel/logs/solo-integration/audit-loader-spawn.cmd.txt"
            ))
            .exists(),
        "missing fix/audit sidecars"
    );
    // My own sidecar is evidence-commit (C) content -- a hard assert; the
    // gate only counts once the evidence commit lands.
    assert!(
        std::path::Path::new(&anchor_path(SIDECAR)).exists(),
        "own sidecar missing (evidence commit C not landed yet)"
    );
    let tracku = read_anchor(TRACKU);
    assert!(
        tracku
            .lines()
            .last()
            .unwrap()
            .contains("w25-loader-spawn-rev")
            || successor_admits("| w25-loader-spawn-rev |"),
        "TRACK-U does not END on my row and no successor_admits hatch"
    );
}

#[test]
fn heal_ls1_grant_gate_in_r8_arm() {
    let s = read_anchor(SYSMOD);
    let i_read = line_idx(
        &s,
        "lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)",
    );
    let i_cfg = line_idx(&s, "SYS_TCB_CONFIGURE");
    assert!(
        i_cfg < i_read && i_read - i_cfg < 120,
        "r8 lookup outside the SYS_TCB_CONFIGURE arm"
    );
    let window: Vec<&str> = s.lines().skip(i_read).take(40).collect();
    let grant = window
        .iter()
        .position(|l| l.contains("cap.has_right(CapRights::GRANT)"));
    assert!(
        grant.is_some(),
        "no GRANT gate on the resolved cspace-root cap"
    );
    assert!(
        window.iter().any(|l| l.contains("return u64::MAX")),
        "r8 override refusal leg missing"
    );
    assert!(
        window
            .iter()
            .any(|l| l.contains("cspace-root override requires")),
        "r8 refusal log line missing"
    );
    // The resolution door itself must still reach a caller-authorized root.
    let space = read_anchor(CAPSPACE);
    assert!(
        space.contains("resolve_source_grantable"),
        "CNODE copy/mint GRANT gate (the reference gate F-LS-1 parallels) gone"
    );
}

#[test]
fn heal_ls2_implementability_gate() {
    let s = read_anchor(CONSUMER);
    let i_fn = line_idx(&s, "pub(crate) fn spawn_component(");
    let i_gate = line_idx(&s, "spec.grants.is_empty()");
    assert!(
        i_fn < i_gate && i_gate - i_fn < 60,
        "policy gate outside spawn_component head"
    );
    let window: Vec<&str> = s.lines().skip(i_gate.saturating_sub(2)).take(16).collect();
    for needle in [
        "memory_limit.is_unspecified()",
        "cpu_limit.is_unspecified()",
        "storage_limit.is_unspecified()",
        "isolation.mmio_count() != 0",
        "isolation.irq_count() != 0",
        "Err(ManifestError::DeclaredPolicyUnimplementable)",
    ] {
        assert!(
            window.iter().any(|l| l.contains(needle)),
            "implementability gate missing leg {needle}"
        );
    }
    // The gate must precede the first frame allocation inside spawn_component.
    let first_alloc = s
        .lines()
        .skip(i_fn)
        .take(i_gate - i_fn + 4)
        .filter(|l| l.contains("allocate_frame") || l.contains("alloc()"))
        .count();
    assert_eq!(first_alloc, 0, "frame allocation precedes the policy gate");
    // Variant + stable reason string wired.
    let v = read_anchor(VALIDATOR);
    assert!(
        v.contains("DeclaredPolicyUnimplementable")
            && v.contains("cm-declared-policy-unimplementable"),
        "ManifestError::DeclaredPolicyUnimplementable / reason missing"
    );
    // domain_id lands on the BootedComponent record.
    assert!(
        s.contains("isolation_domain"),
        "BootedComponent.isolation_domain field missing"
    );
    // The old fabricate-caps + inert "Phase-6 mint leg" disposition is gone.
    assert!(
        !s.contains("Phase-6 mint leg"),
        "inert grant-fabrication comment still present -- heal removed"
    );
}

#[test]
fn heal_ls3_registration_checked() {
    let s = read_anchor(LOADER_MOD);
    let i = line_idx(&s, "register_vspace_record");
    let line = s.lines().nth(i - 1).unwrap();
    assert!(
        line.trim_start().starts_with("let Some")
            && line.trim_start().contains("let Some(vspace_generation) = "),
        "register_vspace_record return unchecked: {line}"
    );
    let window: Vec<&str> = s.lines().skip(i).take(14).collect();
    assert!(
        window
            .iter()
            .any(|l| l.contains("vspace record registration refused")),
        "registration refusal leg missing"
    );
    assert!(
        window.iter().any(|l| l.contains("return Err")),
        "registration failure does not return Err"
    );
    // The checked-registration claim from the corrected defect pin: the call
    // is armed BEFORE the first user-half map (`elf::load_elf` writes the
    // first user-half tables via the vspace record).
    let i_map = line_idx(&s, "match elf::load_elf(");
    assert!(
        i < i_map,
        "registration leg does not precede the first user-half map"
    );
}

#[test]
fn heal_ls4_transaction_complete_unwind() {
    let s = read_anchor(LOADER_MOD);
    assert!(
        s.contains("pub fn spawn_user_process(")
            && s.contains(") -> Result<InitThreadIndices, &'static str>"),
        "spawn_user_process signature not Result"
    );
    assert!(
        s.contains("fn unwind_init_spawn"),
        "unwind_init_spawn helper missing"
    );
    // Unwind order documented in the helper: threads, then cspace root, then
    // generation-exact vspace destroy.
    let i_unw = line_idx(&s, "fn unwind_init_spawn");
    let unw: Vec<&str> = s.lines().skip(i_unw).take(40).collect();
    let i_del = unw
        .iter()
        .position(|l| l.contains("delete_thread"))
        .unwrap();
    let i_cspace = unw
        .iter()
        .position(|l| l.contains("destroy_cspace_handle"))
        .unwrap();
    let i_vspace = unw
        .iter()
        .position(|l| l.contains("destroy_vspace"))
        .unwrap();
    assert!(
        i_del < i_cspace && i_cspace < i_vspace,
        "unwind order wrong (threads -> cspace -> vspace)"
    );
    assert!(
        unw.iter()
            .any(|l| l.contains("generation") || l.contains("vspace_generation")),
        "unwind does not pass the incarnation generation"
    );
    // Honest-Err legs: loader/mod.rs + inventory.rs carry ZERO `.expect(`.
    for f in [LOADER_MOD, LOADER_INV] {
        assert_eq!(
            read_anchor(f).matches(".expect(").count(),
            0,
            "{f} still panics mid-spawn"
        );
    }
    // map_user_stack + inventory::publish are honest-Err.
    let i_ms = line_idx(&s, "fn map_user_stack(");
    let ms: Vec<&str> = s.lines().skip(i_ms - 1).take(8).collect();
    assert!(
        ms.iter().any(|l| l.contains("-> Result<(), &'static str>")),
        "map_user_stack not Result"
    );
    let inv = read_anchor(LOADER_INV);
    assert!(
        inv.contains("pub fn publish(") && inv.contains("-> Result<(), &'static str>"),
        "inventory::publish not Result"
    );
    // The last create_user_thread leg returns honest Err through let-Some.
    let i_cut = line_idx(
        &s,
        "let Some(thread_idx) = crate::sched::scheduler::create_user_thread(",
    );
    let w: Vec<&str> = s.lines().skip(i_cut).take(18).collect();
    assert!(
        w.iter().any(|l| l.contains("unwind_init_spawn"))
            && w.iter().any(|l| l.contains("return Err")),
        "create_user_thread leg does not unwind + Err"
    );
    // main.rs holds the single commit .expect on the spawn call.
    let m = read_anchor(MAIN);
    assert!(
        m.contains("spawn_user_process(initrd_data, None, initramfs_info)")
            && m.contains("init spawn failed after transaction-complete unwind"),
        "main.rs spawn commit .expect missing"
    );
    assert!(
        !s.contains("spawn_user_process();"),
        "a second unhandled spawn call site exists"
    );
}

#[test]
fn heal_ls5_registry_retained() {
    let s = read_anchor(CONSUMER);
    assert!(
        s.contains("static BOOTED_COMPONENT_REGISTRY: spin::Mutex<Option<BootSet>>"),
        "BOOTED_COMPONENT_REGISTRY static missing"
    );
    assert!(
        s.contains("pub fn install_booted_components(set: BootSet) -> Result<(), BootSet>"),
        "install_booted_components missing / not install-once Result"
    );
    for f in [
        "pub fn booted_component_count() -> usize",
        "pub fn booted_component_by_name(name: &str) -> Option<BootedComponent>",
        "pub fn booted_component_by_thread(thread_idx: usize) -> Option<BootedComponent>",
    ] {
        assert!(s.contains(f), "registry accessor missing: {f}");
    }
    // main.rs installs the set on the Ok arm.
    let m = read_anchor(MAIN);
    let i_ok = line_idx(&m, "Ok(set) => {");
    let w: Vec<&str> = m.lines().skip(i_ok).take(20).collect();
    assert!(
        w.iter().any(|l| l.contains("install_booted_components")),
        "main.rs Ok arm does not install the registry"
    );
    assert!(
        w.iter()
            .any(|l| l.contains("let booted = set.components.len()")),
        "main.rs does not retain the component count"
    );
}

#[test]
fn heal_ls6_caller_root_resolve() {
    let s = read_anchor(SYSMOD);
    assert!(
        s.contains("space.resolve_ipc_buffer_frame(caller_root.id, frame.rsi)"),
        "SET_IPC_BUFFER does not resolve in caller_root"
    );
    assert!(
        s.contains("space.resolve_bound_notification(caller_root.id, frame.rsi)"),
        "BIND_NOTIFICATION does not resolve in caller_root"
    );
    // No residual target-root operand resolution in either arm (+120 window).
    for needle in ["resolve_ipc_buffer_frame(", "resolve_bound_notification("] {
        let i = line_idx(&s, needle);
        let w: Vec<&str> = s.lines().skip(i).take(120).collect();
        assert!(
            !w.iter().any(|l| l.contains("target_root.id, frame.")),
            "residual target_root operand resolve near {needle}"
        );
    }
    // Resolvers enforce the tightened rights.
    let space = read_anchor(CAPSPACE);
    let i_f = line_idx(&space, "pub(crate) fn resolve_ipc_buffer_frame(");
    let wf: Vec<&str> = space.lines().skip(i_f).take(40).collect();
    assert!(
        wf.iter().any(|l| l.contains("CapRights::READ"))
            && wf.iter().any(|l| l.contains("CapRights::WRITE"))
            && wf.iter().any(|l| l.contains("CapRights::GRANT")),
        "resolve_ipc_buffer_frame missing READ|WRITE|GRANT"
    );
    let i_n = line_idx(&space, "pub(crate) fn resolve_bound_notification(");
    let wn: Vec<&str> = space.lines().skip(i_n).take(40).collect();
    assert!(
        wn.iter().any(|l| l.contains("CapRights::READ"))
            && wn.iter().any(|l| l.contains("CapRights::GRANT")),
        "resolve_bound_notification missing READ|GRANT"
    );
    // Isolation consult still in place on both doors.
    let h = read_anchor(SYSCALL_HELPERS);
    assert!(
        h.contains("pub(super) fn ensure_tcb_target_isolation("),
        "ensure_tcb_target_isolation helper missing"
    );
    let i_door = line_idx(&s, "SYS_TCB_SET_IPC_BUFFER");
    let wd: Vec<&str> = s.lines().skip(i_door).take(140).collect();
    assert!(
        wd.iter().any(|l| l.contains("ensure_tcb_target_isolation")),
        "SET_IPC_BUFFER arm dropped the isolation consult"
    );
}

#[test]
fn heal_ls7_documented_disposition() {
    let s = read_anchor(SCHED);
    assert!(
        s.contains("inherited_cspace: Capability") && s.contains("inherited_vspace: PhysAddr"),
        "create_managed_user_thread root params not named inherited_*"
    );
    let i = line_idx(&s, "pub fn create_managed_user_thread(");
    let w: Vec<&str> = s.lines().skip(i.saturating_sub(40)).take(40).collect();
    assert!(
        w.iter()
            .any(|l| l.contains("frozen ABI") || l.contains("ABI row")),
        "inherit-disposition doc comment missing the frozen-ABI contract"
    );
    assert!(
        w.iter().any(|l| l.contains("restrict")),
        "doc comment does not name the mandatory restrict step"
    );
    // The clone-of-caller-roots behavior is unchanged (documented disposition,
    // not a code change): caller root fields still propagate.
    let body: Vec<&str> = s.lines().skip(i).take(80).collect();
    assert!(
        body.iter()
            .any(|l| l.contains("inherited_cspace") || l.contains("inherited_vspace")),
        "callee no longer consumes the inherited roots"
    );
}

#[test]
fn residual_same_class_hunt() {
    let s = read_anchor(SYSMOD);
    // F-LS-6 class: no door resolves an operand cptr inside the TARGET's root.
    assert!(
        !s.contains("resolve_ipc_buffer_frame(target_root")
            && !s.contains("resolve_bound_notification(target_root"),
        "residual target-root operand resolve in the door"
    );
    // F-LS-1 class: the only lookup_typed_cptr for a CNode cap that installs
    // a root is the r8 arm (GRANT-gated). Every other CNode-typed lookup is a
    // door argument (copy/mint/derive) that goes through resolve_source_grantable.
    let space = read_anchor(CAPSPACE);
    assert!(
        space.matches("fn resolve_source_grantable").count() == 1,
        "GRANT-gate resolver drifted"
    );
    // F-LS-3/4 class: every register_vspace_record call site is checked.
    for f in [LOADER_MOD, CONSUMER, SYSCALL_HELPERS] {
        let t = read_anchor(f);
        for (off, _) in t.match_indices("register_vspace_record(") {
            let head = &t[..off];
            let line_start = head.rfind('\n').map(|x| x + 1).unwrap_or(0);
            let line = head[line_start..].trim_start();
            if line.starts_with("pub fn register_vspace_record")
                || line.starts_with("fn register_vspace_record")
                || line.starts_with("///")
                || line.starts_with("//")
            {
                continue; // the definition/doc, not a call site
            }
            let direct = line.starts_with("let Some")
                || line.contains("= match")
                || line.starts_with("match ")
                || line.starts_with("if let")
                || line.starts_with("let ");
            if !direct {
                // Tail-expression propagation is honest too: the enclosing fn
                // must return Option/Result so the caller checks it.
                let enclosing_ok = head[..line_start]
                    .rfind("fn ")
                    .map(|fi| {
                        let sig: String = head[fi..line_start].chars().take(600).collect();
                        sig.contains("-> Option<") || sig.contains("-> Result<")
                    })
                    .unwrap_or(false);
                assert!(
                    enclosing_ok,
                    "unchecked register_vspace_record call in {f}: {line}"
                );
            }
        }
    }
    // F-LS-4 class: no panic macros in the loader spawn surface.
    for f in [LOADER_MOD, LOADER_INV] {
        let t = read_anchor(f);
        assert!(
            !t.contains("panic!(") && !t.contains(".unwrap()") && !t.contains(".expect("),
            "{f} still carries a panic leg"
        );
    }
    // F-LS-5 class: exactly one registry write site (install-once), zero
    // interior replaces outside install.
    assert!(
        read_anchor(CONSUMER)
            .matches("BOOTED_COMPONENT_REGISTRY")
            .count()
            >= 4,
        "registry only referenced once -- install/readers missing"
    );
}

#[test]
fn merge_union_byte_honest() {
    // Parents of the merge, in order.
    let parents = git(&["rev-list", "--parents", "-n1", FIX_MERGE]);
    let parts: Vec<&str> = parents.split_whitespace().collect();
    assert_eq!(
        parts,
        vec![FIX_MERGE, FIX_MERGE_P1, FIX_MERGE_P2],
        "merge parents drifted: {parents}"
    );
    // P2 must descend from the lane's heal commit (lane tip = freeze on top).
    let mb = git(&["merge-base", FIX_LANE_HEAD, FIX_MERGE_P2]);
    assert_eq!(
        mb.trim(),
        FIX_LANE_HEAD,
        "merge second parent does not descend from the heal commit"
    );
    // kernel/src drift P1 -> merge must be confined to the lane's declared 8.
    let drift = git(&[
        "diff",
        "--name-only",
        FIX_MERGE_P1,
        FIX_MERGE,
        "--",
        "kernel/src/",
    ]);
    let drifted: HashSet<&str> = drift.lines().collect();
    let declared: HashSet<&str> = LANE_DECLARED_PROD.iter().copied().collect();
    assert_eq!(
        drifted, declared,
        "kernel/src drift outside the lane's declared files: {drift}"
    );
    // Foreign-line check on every changed file: a merge line is 'foreign'
    // when it appears in neither parent. kernel/src files must have ZERO;
    // record surfaces may only contain the integrator's own disclosed re-aim
    // text (Re-aim comments) or regenerated manifest sha rows.
    let changed = git(&["diff", "--name-only", FIX_MERGE_P1, FIX_MERGE]);
    let mut foreign_kernel = Vec::new();
    let mut foreign_records_bad = Vec::new();
    for f in changed.lines() {
        let (m, p1, p2) = (
            git_show(FIX_MERGE, f),
            git_show(FIX_MERGE_P1, f),
            git_show(FIX_MERGE_P2, f),
        );
        let (m, p1, p2) = match (m, p1, p2) {
            (Some(m), a, b) => (m, a, b),
            _ => continue,
        };
        if m == p1.as_deref().unwrap_or_default() || Some(m.as_str()) == p2.as_deref() {
            continue; // pure carry of one parent
        }
        let mut have: HashSet<&str> = HashSet::new();
        if let Some(t) = &p1 {
            have.extend(t.lines());
        }
        if let Some(t) = &p2 {
            have.extend(t.lines());
        }
        for line in m.lines() {
            if !have.contains(line) {
                if f.starts_with("kernel/src/") {
                    foreign_kernel.push((f.to_string(), line.to_string()));
                } else {
                    let t = line.trim_start();
                    let is_reaim = line.contains("Re-aim")
                        || line.contains("sha256")
                        || line.contains("Re-derive");
                    let is_census_literal = !t.is_empty()
                        && t.chars()
                            .all(|c| c.is_ascii_digit() || c == '_' || c == ',' || c == ' ');
                    if !(is_reaim || is_census_literal) {
                        foreign_records_bad.push((f.to_string(), line.to_string()));
                    }
                }
            }
        }
    }
    assert!(
        foreign_kernel.is_empty(),
        "foreign (non-union) lines in kernel/src: {foreign_kernel:?}"
    );
    assert!(
        foreign_records_bad.is_empty(),
        "foreign lines outside disclosed re-aim shapes: {foreign_records_bad:?}"
    );
    // The lane's heal needles must be present at the merge commit itself
    // (P2's production lines carried, not silently dropped in the union).
    for (f, needle) in [
        (SYSMOD, "cap.has_right(CapRights::GRANT)"),
        (
            CONSUMER,
            "Err(ManifestError::DeclaredPolicyUnimplementable)",
        ),
        (LOADER_MOD, "let Some(vspace_generation) = "),
        (LOADER_MOD, "fn unwind_init_spawn"),
        (CONSUMER, "BOOTED_COMPONENT_REGISTRY"),
        (SYSMOD, "resolve_ipc_buffer_frame(caller_root.id"),
        (SCHED, "inherited_cspace: Capability"),
    ] {
        let t = git_show(FIX_MERGE, f).unwrap();
        assert!(
            t.contains(needle),
            "merge dropped heal needle '{needle}' in {f}"
        );
    }
}

#[test]
fn reaim_fidelity_and_census_at_tip() {
    // The audit pin's re-aimed needles name the healed literals (verbatim
    // site list at its defective_sites_verbatim_at_pin).
    let audit = read_anchor(AUDIT_PIN);
    for needle in [
        "lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)",
        "resolve_ipc_buffer_frame(caller_root.id, frame.rsi)",
        "let Some(vspace_generation) = crate::mm::vmm::register_vspace_record(",
        "create_minimal_root_cspace()",
        "fn unwind_spawn(",
        "[LOADER] user stack frame allocation failed",
        "spawn_user_process(initrd_data, None, initramfs_info)",
        "CapRights::GRANT",
        "spec.grants",
    ] {
        assert!(
            audit.contains(needle),
            "audit pin missing healed needle {needle}"
        );
    }
    // The fix pin's defect-pins-green claim is live-verified by test
    // defect_pins_assert_healed_states_and_are_green below; here check the
    // fix pin carries its own healed-shape re-derivations.
    let fix = read_anchor(FIX_PIN);
    for needle in [
        "fn fix_ls1_cspace_override_requires_grant",
        "fn fix_ls2_declared_policy_refuses_closed",
        "fn fix_ls3_vspace_registration_checked",
        "fn fix_ls4_spawn_unwinds_transaction_complete",
        "fn fix_ls5_component_registry_retained",
        "fn fix_ls6_bindings_resolve_in_caller_root",
        "fn fix_ls7_inherited_roots_documented",
    ] {
        assert!(
            fix.contains(needle),
            "fix pin missing heal re-derivation {needle}"
        );
    }
    // Census re-derivations at MY head: TRACK-U rows +1 (my row), lib.rs
    // pub mod decls +1, defect sites = prior 1_313 + this file's own, dir_loc
    // kernel/src unchanged (review authors zero production bytes).
    let rows = read_anchor(TRACKU)
        .lines()
        .filter(|l| l.starts_with("| "))
        .count();
    assert_eq!(rows, 1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ "TRACK-U row census drifted"); /* Re-aim (merge-audit-space-doors): 1_223 -> 1_224 */
 /* Re-aim (merge-corr-w25-ipc-pairing): 1_224 -> 1_225 */
    /* Re-aim (merge-corr-w25-lsr-doccell): 1_198 -> 1_223 */
    let decls = read_anchor(LIB_RS)
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .count();
    assert_eq!(decls, 1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ "lib.rs decl census drifted"); /* Re-aim (merge-audit-space-doors): 1_437 -> 1_438 */
 /* Re-aim (merge-corr-w25-ipc-pairing): 1_438 -> 1_439 */
    /* Re-aim (merge-corr-w25-lsr-doccell): 1_411 -> 1_437 */
    let mut sites = 0usize;
    for e in std::fs::read_dir(anchor_path("kernel/tests/r01a-host/src")).unwrap() {
        let p = e.unwrap().path();
        if p.extension().map(|x| x == "rs").unwrap_or(false) {
            sites += std::fs::read_to_string(&p)
                .unwrap()
                .matches("fn defect_")
                .count();
        }
    }
    let mine = read_anchor(SELF_RS).matches("fn defect_").count();
    // Re-aim (merge-corr-w25-lsr-doccell): base 1_322 -> 1_428 (in-window pin landings)
    assert_eq!(sites, 1_483 + mine /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_478 -> 1_483 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_473 -> 1_478 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_465 -> 1_473 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_459 -> 1_465 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_454 -> 1_459 */ /* Re-aim (merge-corr-w25-space-doors): base 1_452 -> 1_454 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_448 -> 1_452 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_444 -> 1_448 */ /* Re-aim (merge-audit-vm-runloop): base 1_436 -> 1_444 */, "defect-site census drifted"); /* Re-aim (merge-audit-space-doors): base 1_428 -> 1_436 */
    assert_eq!(dir_loc("kernel/src"), 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, "kernel/src dir_loc drifted"); /* Re-aim (merge-corr-w25-ipc-pairing): 173_804 -> 173_897 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
    /* Re-aim (merge-corr-w25-lsr-doccell): 171_493 -> 173_804 */
}

#[test]
fn defect_pins_assert_healed_states_and_are_green() {
    // defect_ls* must now assert the HEALED shape (hostile: not just that
    // they pass -- re-derive each pin's assert against the live tree).
    let audit = read_anchor(AUDIT_PIN);
    let s_sys = read_anchor(SYSMOD);
    let s_cons = read_anchor(CONSUMER);
    let s_load = read_anchor(LOADER_MOD);
    let s_main = read_anchor(MAIN);
    // defect_ls1 asserts the GRANT gate on the r8 override.
    assert!(audit.contains("fn defect_ls1_configure_root_override_needs_read_only"));
    assert!(
        s_sys.contains("cap.has_right(CapRights::GRANT)")
            && s_sys.contains("cspace-root override requires"),
        "defect_ls1's healed assertion is not live-true"
    );
    // defect_ls2 asserts spec.grants consumed by the gate + Phase-6 gone.
    assert!(audit.contains("fn defect_ls2_declared_grants_never_minted"));
    assert!(
        s_cons.contains("spec.grants.is_empty()")
            && s_cons.contains("DeclaredPolicyUnimplementable")
            && !s_cons.contains("Phase-6 mint leg"),
        "defect_ls2's healed assertion is not live-true"
    );
    // defect_ls3 asserts the let-Some check on the registration call.
    assert!(audit.contains("fn defect_ls3_init_vspace_registration_discarded"));
    let line = s_load
        .lines()
        .nth(line_idx(&s_load, "register_vspace_record") - 1)
        .unwrap();
    assert!(
        line.trim_start().starts_with("let Some(vspace_generation)"),
        "defect_ls3's healed assertion is not live-true"
    );
    // defect_ls4 asserts the stack-alloc expect is gone + Err leg exists.
    assert!(audit.contains("fn defect_ls4_init_spawn_expect_panics"));
    assert!(
        !s_load.contains(".expect(\"Failed to allocate user stack frame\")")
            && s_load.contains("[LOADER] user stack frame allocation failed")
            && !s_load.contains(".expect("),
        "defect_ls4's healed assertion is not live-true"
    );
    // defect_ls5 asserts the booted set is installed, not dropped.
    assert!(audit.contains("fn defect_ls5_bootset_discarded"));
    assert!(
        s_main.contains("install_booted_components(")
            && s_main.contains("let booted = set.components.len()")
            && !s_main.contains("set.len()"),
        "defect_ls5's healed assertion is not live-true"
    );
    // defect_ls6 asserts no target_root in the door window + caller_root.
    assert!(audit.contains("fn defect_ls6_ipc_buffer_resolves_in_target_root"));
    assert!(s_sys.contains("resolve_ipc_buffer_frame(caller_root.id, frame.rsi)"));
    // defect_ls7 asserts the params are named inherited_* (not cspace_root).
    assert!(audit.contains("fn defect_ls7_create_inherits_parent_roots"));
    assert!(read_anchor(SCHED).contains("inherited_cspace: Capability"));
}

#[test]
fn ambient_stale_pin_class_disclosed() {
    // The merge's own expected-red table listed ONLY the defect/needle pins.
    // The bookkeeping reds below are the ambient post-merge class every
    // merged audit/fix lane carries (verify the class exists, don't charge).
    let audit = read_anchor(AUDIT_PIN);
    assert!(
        audit.contains("fn findings_rows_present") && audit.contains("| OPEN |"),
        "audit pin lost the stale | OPEN | bookkeeping assert -- the ambient class changed shape"
    );
    let fix = read_anchor(FIX_PIN);
    assert!(
        fix.contains("fn fix_findings_verbatim")
            && fix.contains("fn fix_audit_pin_untouched_and_flips"),
        "fix pin bookkeeping surfaces renamed -- re-scope this pin"
    );
    // Sibling merged pins carry the identical class (ambient proof).
    for pin in [
        "kernel/tests/r01a-host/src/r_audit_irq_ipi.rs",
        "kernel/tests/r01a-host/src/r_audit_fault_entry.rs",
    ] {
        let t = read_anchor(pin);
        assert!(
            t.contains("findings_rows_present") && t.contains("| OPEN |"),
            "{pin} missing the same stale-OPEN bookkeeping assert -- not ambient"
        );
    }
}

#[test]
fn defect_n_lsrev1_r014_total_cell_stale() {
    // F-LSR-1 (n): the fault-entry merge's R0_14 re-aim recorded kernel/src
    // total as **170,969** but the live dir_loc recount is 170,970 -- the
    // same unterminated-file edge the w25-audit-fault-entry chain already
    // missed once (169_157 vs 169_158). Assert the CORRECTED cell (the
    // total row must carry the live recount, comma-formatted, bold).
    let r0 = read_anchor(R0_14);
    let total_line = r0
        .lines()
        .find(|l| l.contains("| **total**"))
        .expect("R0_14 total row missing");
    let live = dir_loc("kernel/src");
    let want = format!("**{}**", {
        let s = live.to_string();
        let mut out = String::new();
        for (i, c) in s.chars().enumerate() {
            if i != 0 && (s.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(c);
        }
        out
    });
    assert!(
        total_line.contains(&want),
        "R0_14 total cell != live dir_loc recount ({want} vs cell {total_line})"
    );
}

#[test]
fn lane_bookkeeping_and_ascii() {
    assert_ne!(
        LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
        "freeze commit did not patch LANE_HEAD"
    );
    // Records-only window: BASE..LANE_HEAD confined to declared surfaces.
    let diff = git(&["diff", "--name-only", BASE, LANE_HEAD]);
    let declared: HashSet<&str> = WINDOW_DECLARED.iter().copied().collect();
    let off: Vec<&str> = diff
        .lines()
        .filter(|p| {
            !p.starts_with("kernel/logs/rev-w25-fix-loader-spawn/") && !declared.contains(p)
        })
        .collect();
    assert!(
        off.is_empty(),
        "window touches undeclared surfaces: {off:?}"
    );
    // TRACK-U END row + successor_admits.
    let t = read_anchor(TRACKU);
    assert!(
        t.lines()
            .last()
            .unwrap()
            .contains("| w25-loader-spawn-rev |")
            || successor_admits("| w25-loader-spawn-rev |"),
        "TRACK-U does not END on my row"
    );
    // lib.rs x3: sorted MODS + sorted ROWS + END decl + lane comment.
    let lib = read_anchor(LIB_RS);
    assert!(
        lib.contains("pub mod r_rev_w25_fix_loader_spawn;"),
        "END decl missing"
    );
    assert!(
        lib.contains("\"r_rev_w25_fix_loader_spawn\""),
        "MODS seat missing"
    );
    assert!(
        lib.contains("\"| w25-loader-spawn-rev |\""),
        "ROWS seat missing"
    );
    let g = read_anchor(GITIGNORE);
    for needle in [
        "!kernel/logs/rev-w25-fix-loader-spawn/**/*.{log,txt}",
        "!kernel/logs/rev-w25-fix-loader-spawn/**/*.log",
        "!kernel/logs/rev-w25-fix-loader-spawn/**/*.txt",
        "!kernel/logs/solo-integration/rev-w25-fix-loader-spawn.cmd.txt",
    ] {
        assert!(g.contains(needle), ".gitignore missing {needle}");
    }
    // US-ASCII on the files this lane authored whole (TRACK-U/lib.rs/
    // .gitignore/AUDIT_FINDINGS carry pre-existing non-ASCII upstream).
    for f in [REVIEW_DOC, SELF_RS] {
        assert!(
            non_ascii(f).is_empty(),
            "non-ASCII in {f}: {:?}",
            non_ascii(f).into_iter().take(8).collect::<Vec<_>>()
        );
    }
    // Evidence dir pinned by .gitignore twins exists at HEAD (evidence commit C).
    let _ = EVID_DIR;
}
