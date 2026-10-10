//! r_rev_corr_vcpu_lifecycle_order -- RECORD-ONLY hostile
//! re-verification of the corr-w25-vcpu-lifecycle-order merge (PR
//! #822, merge `0e082167d`, janitorial `775edf04b`) onto
//! `wave1-integration`.
//!
//! The corr lane healed three findings of
//! `docs/tracku/AUDIT_VM_RUNLOOP.md`:
//!   * F-VR-5 (m): `free_vcpu` scrubs the dying slot's irq_injection
//!     designation -- `inject_dest` compare-exchanged to
//!     INJECT_DEST_NONE scoped to `table_slot`, plus
//!     `pending_dest == Some(table_slot)` drain of
//!     `pending_vector`/`pending_dest` (kernel/src/cap/space.rs).
//!   * F-VR-6 (m): `guest_apic_runtime::observe` runs the fallible
//!     `v.reg_write(VcpuReg::Rip, next)?` BEFORE the shadow
//!     side-effects commit; the old post-`drop(bus)` ordering is
//!     gone (kernel/src/vm/guest_apic_runtime.rs).
//!   * F-VR-7 (n): `provision_vcpu_state` bumps `*next_asid` only
//!     after `VmcbPage::new_zeroed()`/`set_asid`/
//!     `set_guest_boot_real_mode` all succeed (kernel/src/vm.rs).
//!
//! Verified at merged tip `775edf04b` (= this lane's base). This pin
//! asserts on git/text surfaces only -- zero kernel/src bytes.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(std::env::var("R01A_HOST_REPO_ROOT").unwrap_or_else(|_| "/repo".to_string()))
}

fn read_anchor(p: &str) -> String {
    std::fs::read_to_string(repo().join(p)).unwrap_or_else(|e| panic!("read {p}: {e}"))
}

fn git(args: &[&str]) -> Command {
    let mut c = Command::new("git");
    c.args(args).current_dir(repo());
    c
}

fn git_out(args: &[&str]) -> String {
    let o = git(args)
        .output()
        .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    assert!(o.status.success(), "git {args:?} failed");
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// The merge under review.
const CORR_MERGE: &str = "0e082167d3fafa787d073ba956d3eec671afcdca";
/// Integration-side first parent of the merge.
const FIRST_PARENT: &str = "84e66d4dd0f0aba501c6c28d92471d198d90b828";
/// Corr lane tip (second parent).
const LANE_TIP: &str = "8d5534900e99944aed03bb7c619d8c0784f857b0";
/// Merge-base of the two parents.
const MERGE_BASE: &str = "48e7b79aca0dbeec3974978f5a13b2b393089f5e";
/// The merged tip this lane reviews at (janitorial; this lane's base).
const MERGED_TIP: &str = "775edf04b78c68a908dbebf28ae054a6f951f91a";
/// Ambient merges unioned into the merge window (their kernel/src
/// heals are why lane-tip->merge differs on 4 files).
const PENDING_RELATCH_MERGE: &str = "aa2e667dc58d90c185a9b1c699b0d925f86252dc"; // vm.rs
const SPACE_DOORS_MERGE: &str = "8f4e9c9069b1dc97174f155cc1b3d3e3cf652397"; // space.rs
const VMX_RIP_MERGE: &str = "b61fea65e90f3f97842efaded8bc13659602da29"; // vmx/vmxrun
/// This lane's records window.
const BASE: &str = "775edf04b78c68a908dbebf28ae054a6f951f91a";
const LANE_HEAD: &str = "33e71feea93c10be8236e9a9e42d69d80b608315";

const GITIGNORE: &str = ".gitignore";
const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
const AUDIT_DOC: &str = "docs/tracku/AUDIT_VM_RUNLOOP.md";
const CORR_DOC: &str = "docs/tracku/CORR_W25_VCPU_LIFECYCLE_ORDER.md";
const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_vm_runloop.rs";
const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_vcpu_lifecycle_order.rs";
const RELATCH_PIN: &str = "kernel/tests/r01a-host/src/r_rev_corr_vcpu_pending_relatch.rs";
const LSR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_lsr_doccell.rs";
const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_vcpu_lifecycle_order.rs";
const REV_DOC: &str = "docs/tracku/REV_CORR_VCPU_LIFECYCLE_ORDER.md";
const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-vcpu-lifecycle-order.cmd.txt";

const SPACE_RS: &str = "kernel/src/cap/space.rs";
const VM_RS: &str = "kernel/src/vm.rs";
const GUEST_APIC_RUNTIME_RS: &str = "kernel/src/vm/guest_apic_runtime.rs";
const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";

fn name_set(a: &str, b: &str) -> Vec<String> {
    git_out(&["diff", "--name-only", a, b])
        .lines()
        .map(str::to_string)
        .collect()
}

fn minus_lines(a: &str, b: &str, path: &str) -> Vec<String> {
    git_out(&["diff", a, b, "--", path])
        .lines()
        .filter(|l| l.starts_with('-') && !l.starts_with("---"))
        .map(|l| l[1..].to_string())
        .collect()
}

fn plus_lines(a: &str, b: &str, path: &str) -> Vec<String> {
    git_out(&["diff", a, b, "--", path])
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .map(|l| l[1..].to_string())
        .collect()
}

fn blob_at(rev: &str, path: &str) -> String {
    git_out(&["rev-parse", &format!("{rev}:{path}")])
        .trim()
        .to_string()
}

fn wc_loc(text: &str) -> usize {
    // wc -l convention: terminated lines, +1 for a file that does
    // not end in '\n'.
    let n = text.matches('\n').count();
    if text.is_empty() || text.ends_with('\n') {
        n
    } else {
        n + 1
    }
}

/// `wc -l`-equivalent line census over every .rs under dir (same
/// convention as the dir_loc pin cells).
fn dir_loc(dir: &str) -> usize {
    let root = repo().join(dir);
    let mut total = 0usize;
    let mut stack = vec![root];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap_or_else(|e| panic!("read_dir {d:?}: {e}")) {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                // wc -l on bytes: newlines + 1 for an unterminated tail.
                let b = std::fs::read(&p).unwrap();
                let mut n = b.iter().filter(|c| **c == b'\n').count();
                if !b.is_empty() && *b.last().unwrap() != b'\n' {
                    n += 1;
                }
                total += n;
            }
        }
    }
    total
}

fn pos(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("missing needle: {needle}"))
}

/// Extract the body of the first `needle`-marked fn: from `needle`
/// to the closing `}` that dedents to column 0 / `    }` for
/// methods -- used for positional assertions inside one fn.
fn fn_body_at<'a>(text: &'a str, needle: &str) -> &'a str {
    let start = pos(text, needle);
    let rest = &text[start..];
    let end = rest.find("\n}\n").map(|i| i + 3).unwrap_or(rest.len());
    &rest[..end]
}

fn line_idx(text: &str, needle: &str) -> usize {
    text.lines()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("missing line: {needle}"))
}

#[test]
fn merge_identity_and_window() {
    // Two-parent merge, exact parentage.
    let parents = git_out(&["rev-list", "--parents", "-n1", CORR_MERGE]);
    let toks: Vec<&str> = parents.split_whitespace().collect();
    assert_eq!(toks[0], CORR_MERGE);
    assert_eq!(toks.len(), 3, "merge must carry exactly two parents");
    assert_eq!(toks[1], FIRST_PARENT, "first parent = integration tip");
    assert_eq!(toks[2], LANE_TIP, "second parent = corr lane tip");
    assert_eq!(
        git_out(&["merge-base", FIRST_PARENT, LANE_TIP]).trim(),
        MERGE_BASE
    );

    // First-parent->merge kernel/src numstat == exactly the three
    // disclosed heal files: space.rs +19/0, vm.rs +7/-1,
    // guest_apic_runtime.rs +29/-3.
    let numstat = git_out(&[
        "diff",
        "--numstat",
        FIRST_PARENT,
        CORR_MERGE,
        "--",
        "kernel/src",
    ]);
    let got: Vec<(String, String, String)> = numstat
        .lines()
        .map(|l| {
            let mut t = l.split_whitespace();
            (
                t.next().unwrap().to_string(),
                t.next().unwrap().to_string(),
                t.next().unwrap().to_string(),
            )
        })
        .collect();
    let want: Vec<(String, String, String)> = vec![
        ("19".into(), "0".into(), SPACE_RS.into()),
        ("29".into(), "3".into(), GUEST_APIC_RUNTIME_RS.into()),
        ("7".into(), "1".into(), VM_RS.into()),
    ];
    let mut got_sorted = got.clone();
    let mut want_sorted = want.clone();
    got_sorted.sort();
    want_sorted.sort();
    assert_eq!(got_sorted, want_sorted, "P1->merge kernel/src numstat");

    // The three heal blobs are identical at merge and merged tip:
    // the janitorial commit touched zero kernel/src bytes.
    for f in [SPACE_RS, VM_RS, GUEST_APIC_RUNTIME_RS] {
        assert_eq!(
            blob_at(CORR_MERGE, f),
            blob_at(MERGED_TIP, f),
            "janitorial touched {f}"
        );
    }

    // merge->tip kernel/src delta is EMPTY.
    assert!(
        name_set(CORR_MERGE, MERGED_TIP)
            .iter()
            .all(|n| !n.starts_with("kernel/src/")),
        "merge->tip kernel/src delta must be empty"
    );

    // lane-tip->merge kernel/src names are confined to the four
    // ambient-heal files, each attributable to a disclosed ambient
    // merge in the window.
    let ks: Vec<String> = name_set(LANE_TIP, CORR_MERGE)
        .into_iter()
        .filter(|n| n.starts_with("kernel/src/"))
        .collect();
    let want_ks: Vec<String> = [VMX_RS, VMXRUN_RS, SPACE_RS, VM_RS]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(ks, want_ks, "lane-tip->merge kernel/src names");
    let mut ambient: Vec<String> = Vec::new();
    for m in [PENDING_RELATCH_MERGE, SPACE_DOORS_MERGE, VMX_RIP_MERGE] {
        let p1 = git_out(&["rev-parse", &format!("{m}^1")]);
        ambient.extend(
            name_set(p1.trim(), m)
                .into_iter()
                .filter(|n| n.starts_with("kernel/src/")),
        );
    }
    for f in &want_ks {
        assert!(
            ambient.contains(f),
            "{f} difference not attributable to a disclosed ambient merge"
        );
    }

    // Every other delta file is a records surface: junctions, docs,
    // kernel/tests pins, kernel/logs evidence.
    for n in name_set(LANE_TIP, CORR_MERGE) {
        assert!(
            n.starts_with("kernel/src/")
                || n.starts_with("kernel/tests/")
                || n.starts_with("kernel/logs/")
                || n.starts_with("docs/")
                || n == GITIGNORE
                || n == TRACK_U,
            "undisclosed merge-window surface: {n}"
        );
    }
}

#[test]
fn union_junctions_byte_honest() {
    // Junctions drop zero content lines.
    for p in [GITIGNORE, TRACK_U, LIB_RS] {
        let minus = minus_lines(LANE_TIP, CORR_MERGE, p);
        assert!(minus.is_empty(), "{p} union dropped {} lines", minus.len());
    }

    // The ledger's only removals are the fourteen re-resolved | F-
    // rows plus one blank separator.
    for m in minus_lines(LANE_TIP, CORR_MERGE, AUDIT_FINDINGS) {
        assert!(
            m.trim().is_empty() || m.starts_with("| F-"),
            "ledger removed a non-finding line: {m}"
        );
    }

    // R0_14 removals are confined to the fused census-cell rows.
    for m in minus_lines(LANE_TIP, CORR_MERGE, R0_14) {
        assert!(
            m.contains(',') && m.chars().any(|c| c.is_ascii_digit()),
            "R0_14 removed a non-census line: {m}"
        );
    }

    // Audit pin removals == the disclosed classes: the OPEN want
    // line, the old 2_305 lexical census literal, the F-VR-2/3/4
    // defective-evidence needles swapped to healed literals, and the
    // four census cells.
    let audit_allowed = [
        "| OPEN |",
        "2_305",
        "let _ = vmcb.set_int_vector",
        "init_pending = true",
        "pause_pending = true",
        "staged_inject, staged_msr, staged_io, pending_vector",
        "1_227",
        "1_441",
        "1_458",
        "173_903",
        "assert!(",
    ];
    for m in minus_lines(LANE_TIP, CORR_MERGE, AUDIT_PIN) {
        let punctuation = m
            .trim()
            .chars()
            .all(|c| matches!(c, ')' | ';' | '(' | '{' | '}'));
        assert!(
            punctuation || audit_allowed.iter().any(|t| m.contains(t)),
            "audit pin removed an undisclosed line: {m}"
        );
    }

    // Corr pin removals == its four live census cells only.
    for m in minus_lines(LANE_TIP, CORR_MERGE, CORR_PIN) {
        assert!(
            ["1_228", "1_442", "1_462", "173_954"]
                .iter()
                .any(|t| m.contains(t)),
            "corr pin removed an undisclosed line: {m}"
        );
    }

    // lsr pin removals == census/doccell literals only.
    for m in minus_lines(LANE_TIP, CORR_MERGE, LSR_PIN) {
        assert!(
            m.contains("Re-aim")
                || m.contains(|c: char| c.is_ascii_digit())
                    && [
                        "173_903", "173,903", "174,754", "21,633", "19,920", "8,186", "1_227",
                        "1_441", "1_458", "| 1 |", "| 363 |", "| 15 |", "| 0 |"
                    ]
                    .iter()
                    .any(|t| m.contains(t)),
            "lsr pin removed an undisclosed line: {m}"
        );
    }

    // Sibling rev pins: removals confined to census cells carrying
    // Re-aim provenance or bare census literals.
    for p in [
        "kernel/tests/r01a-host/src/r_rev_corr_pmm_cdt.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_pmm_freedoc.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_ipc_pairing.rs",
    ] {
        for m in minus_lines(LANE_TIP, CORR_MERGE, p) {
            assert!(
                m.contains("Re-aim") || m.chars().any(|c| c.is_ascii_digit()),
                "{p} removed an undisclosed line: {m}"
            );
        }
    }

    // Every OTHER kernel/tests pin in the window drops only census
    // or comment/doc lines with digits -- no content rewrites.
    for n in name_set(LANE_TIP, CORR_MERGE) {
        if !n.starts_with("kernel/tests/r01a-host/src/")
            || n == AUDIT_PIN
            || n == CORR_PIN
            || n == LSR_PIN
            || n == LIB_RS
        {
            continue;
        }
        for m in minus_lines(LANE_TIP, CORR_MERGE, &n) {
            let t = m.trim();
            let punctuation = t
                .chars()
                .all(|c| matches!(c, ')' | ';' | '(' | '{' | '}' | ','));
            let disclosed = [
                "Re-aim", "| F-", "OPEN", "MERGED", "let _ =", "assert", "pending", "vmcb",
                "staged", "inject", "iommu", "mine", "->", "| ", "want",
            ];
            assert!(
                punctuation
                    || t.is_empty()
                    || m.chars().any(|c| c.is_ascii_digit())
                    || t.starts_with("//")
                    || disclosed.iter().any(|d| m.contains(d)),
                "{n} removed an undisclosed line: {m}"
            );
        }
    }
}

#[test]
fn vr5_teardown_scrubs_designation() {
    // F-VR-5 REAL: free_vcpu scrubs the dying slot's designation.
    let space = read_anchor(SPACE_RS);
    let body = fn_body_at(&space, "fn free_vcpu(");
    assert!(body.contains("inject_dest.compare_exchange"));
    assert!(body.contains("INJECT_DEST_NONE"));
    assert!(body.contains("pending_dest == Some(table_slot)"));
    // The scrub is scoped to the dying slot: compare_exchange's
    // expected value names table_slot, and the pending drain is
    // gated on pending_dest == Some(table_slot).
    let cx = pos(body, "inject_dest.compare_exchange");
    let win = &body[cx..cx + 260.min(body.len() - cx)];
    assert!(
        win.contains("table_slot as u8"),
        "the designation scrub must be scoped to the dying slot"
    );
    // It runs while the Vm still exists, before the vcpu registry
    // cell clears.
    let vm_arm = pos(body, "if let Some(vm) = self.vm_object_mut(vm_id)");
    assert!(vm_arm < cx, "the scrub must run inside the live-Vm arm");
    let drop_cell = pos(body, "self.vcpus");
    assert!(
        cx < drop_cell,
        "the designation scrub must precede the registry drop"
    );
}

#[test]
fn vr6_observe_retires_before_commit() {
    // F-VR-6 REAL: the fallible RIP write runs BEFORE the shadow
    // side-effects commit; the old post-drop ordering is gone.
    let obs = read_anchor(GUEST_APIC_RUNTIME_RS);
    let body = fn_body_at(&obs, "pub fn observe(");
    let retires = pos(body, "let retires = match offset");
    let write = pos(body, "v.reg_write(VcpuReg::Rip, next)?;");
    let complete = pos(body, "let complete = match offset");
    let drop_bus = pos(body, "drop(bus);");
    assert!(
        retires < write && write < complete && complete < drop_bus,
        "order must be retires -> fallible write -> complete arms -> drop"
    );
    // The banned post-drop write literal is gone file-wide.
    let banned = "drop(bus);\n    if complete {\n        if let Some(next) = next {\n            v.reg_write(VcpuReg::Rip, next)?;";
    assert!(
        !obs.contains(banned),
        "the defective post-drop RIP-write ordering is back"
    );
    // Between the retires computation and the fallible write, no
    // shadow state mutates (the icr_high read inside retires is
    // read-only; every `bus.local[target].X = value` assignment
    // lives in the complete arms after the write).
    let between = &body[retires..write];
    assert!(
        !between.contains("= value") && !between.contains(".eoi()"),
        "shadow side-effects must not run before the fallible write"
    );
}

#[test]
fn vr7_asid_commits_after_provision() {
    // F-VR-7 REAL: the ASID counter commits only after every
    // fallible provision leg succeeds.
    let vm = read_anchor(VM_RS);
    let body = fn_body_at(&vm, "fn provision_vcpu_state(");
    let preflight = pos(body, "if *next_asid >= caps.asid_count");
    let alloc = pos(body, "VmcbPage::new_zeroed()");
    let set_asid = pos(body, "set_asid");
    let boot = pos(body, "set_guest_boot_real_mode");
    let bump = pos(body, "*next_asid += 1");
    assert!(
        preflight < alloc && alloc < set_asid && set_asid < boot && boot < bump,
        "the bump must land after alloc + asid + boot legs"
    );
    // The fallible legs propagate with `?` before the bump.
    for leg in [
        "VmcbPage::new_zeroed()",
        "set_asid(",
        "set_guest_boot_real_mode(",
    ] {
        let i = pos(body, leg);
        let tail = &body[i..(i + 220).min(body.len())];
        assert!(
            tail[..pos(tail, ";").min(tail.len())].contains('?'),
            "{leg} must propagate errors before the bump"
        );
    }
}

#[test]
fn audit_doc_addendum_closes_rows() {
    // The review doc's corrective addendum is present and closes the
    // three findings.
    let doc = read_anchor(AUDIT_DOC);
    let add = pos(
        &doc,
        "## Corrective addendum (corr-w25-vcpu-lifecycle-order)",
    );
    let tail = &doc[add..];
    for id in ["F-VR-5", "F-VR-6", "F-VR-7"] {
        assert!(
            tail.lines().any(|l| l.contains(id) && l.contains("CLOSED")),
            "addendum row for {id} not CLOSED"
        );
    }
    // The lane-tip->merge audit-doc delta is append-only (zero
    // content removals -- the lone `^-` is the file header fence).
    let minus = minus_lines(LANE_TIP, CORR_MERGE, AUDIT_DOC);
    assert!(
        minus.iter().all(|m| m.trim().is_empty()),
        "audit doc union dropped content"
    );
    // The corr doc lands byte-identical at merge.
    assert_eq!(blob_at(LANE_TIP, CORR_DOC), blob_at(CORR_MERGE, CORR_DOC));
}

#[test]
fn defect_flips_via_real_literals() {
    // The audit pin's three defect fns stand verbatim -- the
    // janitorial re-aimed only the ledger-want line, the lexical
    // census literal, and the verbatim-at-pin evidence block, every
    // one carrying Re-aim provenance.
    let pin = read_anchor(AUDIT_PIN);
    for f in [
        "fn defect_vr5_teardown_scrubs_inject_designation",
        "fn defect_vr6_observe_commits_after_last_fallible",
        "fn defect_vr7_asid_commits_after_provision",
    ] {
        assert!(pin.contains(f), "audit pin missing {f}");
    }
    // defect_vr5: the janitorial swapped the flat negative needle to
    // healed-literal evidence.
    assert!(pin.contains("fv.contains(\"inject_dest.compare_exchange\")"));
    assert!(pin.contains("fv.contains(\"pending_dest == Some(table_slot)\")"));
    // defect_vr6: banned-literal assert stands verbatim.
    assert!(pin.contains("!obs.contains("));
    // defect_vr7: the alloc<bump polarity assert stands.
    assert!(pin.contains("alloc < bump"));
    // The ledger-want map now flips F-VR-5/6/7 to MERGED.
    assert!(pin.contains("\"F-VR-5\", \"F-VR-6\", \"F-VR-7\""));

    // Every janitorial-touched assert carries Re-aim provenance:
    // each plus line in the merge->tip audit-pin diff either names
    // the merge or sits under a Re-aim comment line in the same
    // hunk.
    let plus = plus_lines(CORR_MERGE, MERGED_TIP, AUDIT_PIN);
    assert!(!plus.is_empty());
    for (i, l) in plus.iter().enumerate() {
        let tagged = l.contains("Re-aim (merge-corr-w25-vcpu-lifecycle-order)");
        let code = !l.trim_start().starts_with("//") && !l.trim().is_empty();
        if code && !tagged {
            let covered = plus[..i]
                .iter()
                .rev()
                .take(4)
                .any(|p| p.contains("Re-aim (merge-corr-w25-vcpu-lifecycle-order)"));
            assert!(covered, "untagged janitorial audit-pin assert: {l}");
        }
    }

    // Ledger rows stamped MERGED by the corr lane.
    let ledger = read_anchor(AUDIT_FINDINGS);
    for id in ["F-VR-5", "F-VR-6", "F-VR-7"] {
        assert!(
            ledger.lines().any(|l| l.starts_with(&format!("| {id} |"))
                && l.contains("corr-w25-vcpu-lifecycle-order")
                && l.contains("MERGED")),
            "ledger row {id} not stamped MERGED"
        );
    }

    // The corr pin's heal re-derivation fns stand.
    let cpin = read_anchor(CORR_PIN);
    for f in [
        "fn corr_vr5_teardown_scrubs_designation",
        "fn corr_vr6_observe_retires_before_commit",
        "fn corr_vr7_asid_commits_after_provision",
    ] {
        assert!(cpin.contains(f), "corr pin missing {f}");
    }
}

#[test]
fn integrator_edits_disclosed_and_census_honest() {
    // Re-measure the census AT THE MERGE (not at tip): TRACK-U
    // `| ` rows 1_236, lib.rs `pub mod ` decls 1_450, `fn defect_`
    // sites 1_497, kernel/src dir_loc 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */.
    let tu = git_out(&["show", &format!("{CORR_MERGE}:{TRACK_U}")]);
    assert_eq!(
        tu.lines().filter(|l| l.starts_with("| ")).count(),
        1_236,
        "merge-time TRACK-U rows"
    );
    let lib = git_out(&["show", &format!("{CORR_MERGE}:{LIB_RS}")]);
    assert_eq!(
        lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
        1_450,
        "merge-time decls"
    );
    let sites: usize = {
        let names = git_out(&[
            "ls-tree",
            "-r",
            "--name-only",
            CORR_MERGE,
            "--",
            "kernel/tests/r01a-host/src",
        ]);
        names
            .lines()
            .filter(|n| n.ends_with(".rs"))
            .map(|n| {
                git_out(&["show", &format!("{CORR_MERGE}:{n}")])
                    .matches("fn defect_")
                    .count()
            })
            .sum()
    };
    assert_eq!(sites, 1_497, "merge-time defect sites");
    // kernel/src dir_loc at merge == 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (wc-loc over .rs).
    let loc_merge: usize = {
        let names = git_out(&[
            "ls-tree",
            "-r",
            "--name-only",
            CORR_MERGE,
            "--",
            "kernel/src",
        ]);
        names
            .lines()
            .filter(|n| n.ends_with(".rs"))
            .map(|n| wc_loc(&git_out(&["show", &format!("{CORR_MERGE}:{n}")])))
            .sum()
    };
    assert_eq!(loc_merge, 174_805, "merge-time dir_loc");

    // R0_14 cells at merge: cap/ 20,658, vm/ 389, top-level 8,296,
    // total 174,805 -- and they recount true against the tree.
    let r0 = git_out(&["show", &format!("{CORR_MERGE}:{R0_14}")]);
    assert!(r0.contains("20,658"), "cap/ cell");
    assert!(r0.contains("389"), "vm/ cell");
    assert!(r0.contains("8,296"), "top-level cell");
    assert!(r0.contains("174,805"), "total cell");
    // Recount cap/ and vm/ and top-level at merge.
    let cap_loc: usize = {
        let names = git_out(&[
            "ls-tree",
            "-r",
            "--name-only",
            CORR_MERGE,
            "--",
            "kernel/src/cap",
        ]);
        names
            .lines()
            .filter(|n| n.ends_with(".rs"))
            .map(|n| wc_loc(&git_out(&["show", &format!("{CORR_MERGE}:{n}")])))
            .sum()
    };
    assert_eq!(cap_loc, 20_658, "cap/ recount at merge");
    let vm_loc: usize = {
        let names = git_out(&[
            "ls-tree",
            "-r",
            "--name-only",
            CORR_MERGE,
            "--",
            "kernel/src/vm",
        ]);
        names
            .lines()
            .filter(|n| n.ends_with(".rs"))
            .map(|n| wc_loc(&git_out(&["show", &format!("{CORR_MERGE}:{n}")])))
            .sum()
    };
    assert_eq!(vm_loc, 389, "vm/ recount at merge");
    let top_loc: usize = {
        let names = git_out(&["ls-tree", "--name-only", CORR_MERGE, "kernel/src/"]);
        names
            .lines()
            .filter(|n| n.ends_with(".rs"))
            .map(|n| wc_loc(&git_out(&["show", &format!("{CORR_MERGE}:{n}")])))
            .sum()
    };
    assert_eq!(top_loc, 8_296, "top-level recount at merge");
}

#[test]
fn merge_to_tip_janitorial_disclosed() {
    // The janitorial commit touched exactly the four disclosed pin
    // files -- nothing else.
    let names = name_set(CORR_MERGE, MERGED_TIP);
    let mut want: Vec<&str> = vec![AUDIT_PIN, CORR_PIN, RELATCH_PIN, LSR_PIN];
    let mut got: Vec<&str> = names.iter().map(String::as_str).collect();
    want.sort();
    got.sort();
    assert_eq!(got, want, "janitorial window files");

    // Every plus line in that window is either a Re-aim comment, a
    // comment carrying Re-aim provenance inline, or code inside a
    // Re-aim-tagged hunk -- verify each file's diff contains the
    // merge tag.
    for f in [AUDIT_PIN, CORR_PIN, RELATCH_PIN, LSR_PIN] {
        let diff = git_out(&["diff", CORR_MERGE, MERGED_TIP, "--", f]);
        assert!(
            diff.contains("Re-aim (merge-corr-w25-vcpu-lifecycle-order)"),
            "{f} janitorial edit lacks merge provenance"
        );
    }

    // The disclosed janitorial classes: audit pin flips the want
    // map to include F-VR-5/6/7 and re-aims the lexical census to
    // 2_348; lsr pin re-aims the doc total cell to **174,805**;
    // corr pin flips its ledger-want to MERGED and relaxes the ROWS
    // seat for the duplicated audit-row cell; relatch pin re-aims
    // the F-VR-5/6/7 armed-state asserts to the MERGED stamp.
    let audit_plus = plus_lines(CORR_MERGE, MERGED_TIP, AUDIT_PIN).join("\n");
    assert!(audit_plus.contains("F-VR-5"));
    assert!(audit_plus.contains("2_348"));
    let lsr_plus = plus_lines(CORR_MERGE, MERGED_TIP, LSR_PIN).join("\n");
    assert!(lsr_plus.contains("174,805"));
    let corr_plus = plus_lines(CORR_MERGE, MERGED_TIP, CORR_PIN).join("\n");
    assert!(corr_plus.contains("MERGED"));
    assert!(corr_plus.contains("take(4)"));
    let relatch_plus = plus_lines(CORR_MERGE, MERGED_TIP, RELATCH_PIN).join("\n");
    assert!(relatch_plus.contains("F-VR-5"));
    assert!(relatch_plus.contains("MERGED"));

    // Marker scan: no conflict-marker line survives anywhere in the
    // lane-tip->merge window or merge->tip window.
    for (a, b) in [(LANE_TIP, CORR_MERGE), (CORR_MERGE, MERGED_TIP)] {
        for n in name_set(a, b) {
            let body = git_out(&["show", &format!("{b}:{n}")]);
            for l in body.lines() {
                assert!(
                    !(l.starts_with("<<<<<<<")
                        || l.starts_with(">>>>>>>")
                        || l.starts_with("|||||||")),
                    "conflict marker in {n}: {l}"
                );
            }
        }
    }
}

#[test]
fn census_cells_live() {
    // Live census at the lane head: rows 1_238 (base 1_237 + my END
    // row), decls 1_452 (base 1_451 + my END decl), defect sites
    // 1_497 + my own `fn defect_` occurrences, dir_loc 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */.
    let tu = read_anchor(TRACK_U);
    assert_eq!(
        tu.lines().filter(|l| l.starts_with("| ")).count(),
        1_249, /* Re-aim (merge-corr-w25-io-irte): +1 row */
        /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 row */ /* Re-aim (merge-w25-audit-sched): +1 END row */
        /* Re-aim (merge-rev-corr-u31-rev1): +1 END row */ /* Re-aim (merge-w25-audit-iommu): +1 END row */ /* Re-aim (merge-w25-audit-loader): +1 END row */ /* Re-aim (merge-corr-w25-u31-rev1): +1 END row */ /* Re-aim (merge-rev-corr-lsr-rev1): +1 END row */ /* Re-aim (merge-rev-corr-space-doors): +1 END row */ /* Re-aim (merge-rev-corr-pmm-freedoc): +1 END row */ /* Re-aim (merge-rev-corr-vmx-rip-order): +1 END row */ /* Re-aim (merge-rev-corr-vcpu-lifecycle-order): +1 lane END row since pin-point */
        "TRACK-U `| ` row census drifted"
    );
    let lib = read_anchor(LIB_RS);
    assert_eq!(
        lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
        1_463, /* Re-aim (merge-corr-w25-io-irte): +1 decl */
        /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 decl */ /* Re-aim (merge-w25-audit-sched): +1 END decl */
        /* Re-aim (merge-rev-corr-u31-rev1): +1 END decl */ /* Re-aim (merge-w25-audit-iommu): +1 END decl */ /* Re-aim (merge-w25-audit-loader): +1 END decl */ /* Re-aim (merge-corr-w25-u31-rev1): +1 END decl */ /* Re-aim (merge-rev-corr-lsr-rev1): +1 END decl */ /* Re-aim (merge-rev-corr-space-doors): +1 END decl */ /* Re-aim (merge-rev-corr-pmm-freedoc): +1 END decl */ /* Re-aim (merge-rev-corr-vmx-rip-order): +1 END decl */ /* Re-aim (merge-rev-corr-vcpu-lifecycle-order): +1 lane END decl since pin-point */
        "pub mod decl census drifted"
    );
    let mine = read_anchor(PIN_RS).matches("fn defect_").count();
    let sites: usize = {
        let root = repo().join("kernel/tests/r01a-host/src");
        let mut s = 0usize;
        for e in std::fs::read_dir(&root).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                s += std::fs::read_to_string(&p)
                    .unwrap()
                    .matches("fn defect_")
                    .count();
            }
        }
        s
    };
    assert_eq!(
        sites,
        1_560 + mine,
        /* Re-aim (merge-w25-audit-sched): base 1_546 -> 1_560 (+14) */ /* Re-aim (merge-rev-corr-u31-rev1): base 1_537 -> 1_546 (+9) */ /* Re-aim (merge-w25-audit-iommu): base 1_530 -> 1_537 (+7) */ /* Re-aim (merge-w25-audit-loader): base 1_523 -> 1_530 (+7) */ /* Re-aim (merge-rev-corr-lsr-rev1): base 1_515 -> 1_523 (+8) */ /* Re-aim (merge-rev-corr-space-doors): base 1_508 -> 1_515 (+7) */ /* Re-aim (merge-rev-corr-pmm-freedoc): base 1_503 -> 1_508 (+5 r_rev_corr_pmm_freedoc pin occurrences) */
        "defect_ site census drifted"
    ); /* Re-aim (merge-rev-corr-vmx-rip-order): base 1_497 -> 1_503 (+6 r_rev_corr_vmx_rip_order pin occurrences) */
    assert_eq!(
        dir_loc("kernel/src"),
        174_942,
        /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */
        "kernel/src dir_loc drifted"
    );
}

#[test]
fn window_diff_is_records_only() {
    // This lane's window (BASE..LANE_HEAD) is records-only: zero
    // kernel/src bytes, and every touched surface is a lane record.
    assert_ne!(LANE_HEAD, "LANE_HEAD_TOFREEZE", "freeze the head");
    let names = name_set(BASE, LANE_HEAD);
    assert!(!names.is_empty());
    for n in &names {
        assert!(
            !n.starts_with("kernel/src/"),
            "rev-corr lanes are RECORD-ONLY: {n}"
        );
        assert!(
            *n == PIN_RS
                || *n == REV_DOC
                || *n == SIDECAR
                || *n == GITIGNORE
                || *n == TRACK_U
                || *n == LIB_RS
                || *n == AUDIT_FINDINGS
                || n.starts_with("kernel/logs/rev-corr-vcpu-lifecycle-order/"),
            "undisclosed lane surface: {n}"
        );
    }
}

#[test]
fn rev_corr_bookkeeping_and_ascii() {
    // MODS sorted seat: r_rev_corr_pmm_cdt < mine <
    // r_rev_corr_vcpu_pending_relatch.
    let lib = read_anchor(LIB_RS);
    let mods: Vec<&str> = lib
        .lines()
        .filter(|l| l.trim_start().starts_with('"'))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let i = mods
        .iter()
        .position(|m| *m == "r_rev_corr_vcpu_lifecycle_order")
        .expect("MODS seat");
    assert_eq!(mods[i - 1], "r_rev_corr_u31_rev1"); /* Re-aim (merge-rev-corr-u31-rev1): u31_rev1 sorts between space_doors and mine */
    /* Re-aim (merge-rev-corr-space-doors): space_doors sorts between pmm_freedoc and mine */
    /* Re-aim (merge-rev-corr-pmm-freedoc): newer pin admitted sorted between pmm_cdt and mine */
    assert_eq!(mods[i + 1], "r_rev_corr_vcpu_pending_relatch");

    // ROWS pair-adjacent after the corr row.
    let rows: Vec<&str> = lib
        .lines()
        .filter(|l| l.contains("| "))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let ri = rows
        .iter()
        .position(|r| *r == "| corr-w25-vcpu-lifecycle-order |")
        .expect("corr row seat");
    assert_eq!(
        rows[ri + 1],
        "| rev-corr-vcpu-lifecycle-order |",
        "rev-corr row must sit pair-adjacent after the corr row"
    );

    // The END decl carries the successor_admits lane comment and is
    // the file's last `pub mod`.
    let needle = "pub mod r_rev_corr_vcpu_lifecycle_order;";
    let last_decl = lib.rfind(needle).expect("END decl missing");
    let after = &lib[last_decl + needle.len()..];
    assert!(
        /* Re-aim (merge-rev-corr-vmx-rip-order): newer decl admitted after mine */
        !after.contains("pub mod ") || after.contains("pub mod r_rev_corr_vmx_rip_order;"),
        "another decl follows mine (unaccounted)"
    );
    let prior = &lib[..last_decl];
    assert!(
        prior[prior.rfind("// rev-corr-vcpu-lifecycle-order").unwrap_or(0)..]
            .contains("Decl at END"),
        "lane comment block missing"
    );

    // TRACK-U END row.
    let tu = read_anchor(TRACK_U);
    let tail = tu.lines().last().unwrap_or("");
    // Re-aim (merge-rev-corr-vmx-rip-order): a newer lane END row was appended after mine;
    // mine must still exist in the final rows.
    assert!(
        tail.starts_with("| rev-corr-vcpu-lifecycle-order |")
            || tail.starts_with("| rev-corr-vmx-rip-order |")
            || tail.starts_with("| rev-corr-pmm-freedoc |")
            || tail.starts_with("| rev-corr-space-doors |")
            || tail.starts_with("| rev-corr-lsr-rev1 |")
            || tail.starts_with("| corr-w25-u31-rev1 |")
            || tail.starts_with("| audit-w25-loader |")
            || tail.starts_with("| audit-iommu |")
            || tail.starts_with("| rev-corr-u31-rev1 |")
            || tail.starts_with("| audit-w25-sched |")
            || tail.starts_with("| corr-w25-ld2-bootinfo |")
            || tail.starts_with("| corr-w25-io-irte |"), /* Re-aim (merge-corr-w25-io-irte): newer lane END row */
        "TRACK-U END row"
    );
    assert!(
        tu.lines()
            .any(|l| l.starts_with("| rev-corr-vcpu-lifecycle-order |")),
        "my END row missing"
    );

    // .gitignore negations: brace line + unbraced twins + sidecar.
    let gi = read_anchor(GITIGNORE);
    for needle in [
        "!kernel/logs/rev-corr-vcpu-lifecycle-order/**/*.{log,txt}",
        "!kernel/logs/rev-corr-vcpu-lifecycle-order/**/*.log",
        "!kernel/logs/rev-corr-vcpu-lifecycle-order/**/*.txt",
        "!kernel/logs/solo-integration/rev-corr-vcpu-lifecycle-order.cmd.txt",
    ] {
        assert!(gi.contains(needle), ".gitignore missing {needle}");
    }

    // The ledger carries a clean-records section for this lane (no
    // new | F- rows minted -- SOUND).
    let ledger = read_anchor(AUDIT_FINDINGS);
    let sec = pos(&ledger, "### rev-corr-vcpu-lifecycle-order findings");
    // Re-aim (merge-rev-corr-vmx-rip-order): bound the scan to this
    // section only -- a newer lane's section (with its own finding
    // rows) was appended after.
    let tail = &ledger[sec..];
    let end = tail[1..].find("### ").map(|i| i + 1).unwrap_or(tail.len());
    let tail = &tail[..end];
    assert!(tail.contains("Clean-records note"));
    assert!(
        !tail.lines().any(|l| l.starts_with("| F-")),
        "a SOUND lane must not mint finding rows"
    );

    // The review doc carries the verdict.
    let doc = read_anchor(REV_DOC);
    assert!(doc.contains("VERDICT: SOUND"));

    // Sidecar exists.
    assert!(Path::new(&repo().join(SIDECAR)).exists(), "sidecar missing");

    // US-ASCII on the authored files.
    for f in [PIN_RS, REV_DOC, SIDECAR] {
        let t = read_anchor(f);
        assert!(t.is_ascii(), "{f} carries non-ASCII bytes");
    }
    // Line-level ASCII on the junction lines I added.
    for l in lib.lines().chain(tu.lines()) {
        if l.contains("rev-corr-vcpu-lifecycle-order") {
            assert!(l.is_ascii(), "non-ASCII line: {l}");
        }
    }
}

#[test]
fn abi_freeze_gate_observed() {
    // The merge commit subject and the sidecar both record the
    // abi-freeze gate result; records-only lanes do not re-open the
    // ABI surface.
    let subject = git_out(&["log", "-1", "--format=%s", CORR_MERGE]);
    assert!(
        subject.contains("abi-freeze PASS"),
        "merge subject: {subject}"
    );
}
