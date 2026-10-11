//! w25-audit-vm-lifecycle2 -- record-only audit pin module.
//!
//! Deep static audit of the VM lifecycle boundary: every `SYS_VM_*` /
//! `SYS_VCPU_*` door arm in `cap/space.rs` (create / derive / map /
//! unmap / inject / reset / init / intercept / run_prepare / pause /
//! kick / regs / sregs) and the owning state machinery in `vm.rs`
//! (provision, run, pause, kick, detach, inject delivery epoch,
//! teardown, flush masks), plus the guest-apic bus runtime and the
//! vmx/vmxrun/svm handoff surfaces as re-verified healed seams.
//! Verdict 0c / 0M / 0m / 1n proven + 2 candidates. This module asserts the lane records
//! exist, re-derives the pin-point censuses, pins defective sites
//! verbatim, and carries `defect_vl2_*` pins asserting the HEALED
//! shape of each finding -- those are red-by-design until a fix lane
//! lands. Record-only contract: zero `kernel/src` bytes in the window.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

const DOC: &str = "docs/tracku/reviews/w25-audit-vm-lifecycle2.md";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_audit_vm_lifecycle2.rs";

// Deep-walk census scope (every line read).
const VM_RS: &str = "kernel/src/vm.rs";
const GUEST_APIC_RUNTIME_RS: &str = "kernel/src/vm/guest_apic_runtime.rs";
const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";

const SCOPE: &[&str] = &[VM_RS, GUEST_APIC_RUNTIME_RS, VMX_RS, VMXRUN_RS, SVM_RS];

// Enumerated consumer sites read at site.
const SPACE_RS: &str = "kernel/src/cap/space.rs";
const MOD_RS: &str = "kernel/src/syscall/mod.rs";

const BASE: &str = "bed02437b5272121e0bd2ccb6c01b7ca654ed47a";
const BASE_SHORT: &str = "bed02437b";

// The records-pin commit fills this once content lands.
const LANE_HEAD: &str = "f6c0be431f43a5f9d002481e75ef733e601303a1";

fn repo_root() -> PathBuf {
    PathBuf::from(
        std::env::var("R01A_HOST_REPO_ROOT")
            .expect("R01A_HOST_REPO_ROOT must name the repository root"),
    )
}

fn read_anchor(path: &str) -> String {
    let full = repo_root().join(path);
    fs::read_to_string(&full).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

fn scope_text(path: &str) -> String {
    read_anchor(path)
}

fn wc_loc(text: &str) -> usize {
    text.lines().count()
}

/// Strip `//` line comments (line-at-a-time; the codebase does not
/// nest block comments inside code lines we needle) so a lexical
/// assert can never be satisfied by a comment's word alone -- the
/// F-BH2 / F-VD-3 re-aim class this lane learned the hard way.
fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_block = false;
    for line in text.lines() {
        let mut work = line.to_string();
        loop {
            if in_block {
                match work.find("*/") {
                    Some(i) => {
                        work = work[i + 2..].to_string();
                        in_block = false;
                    }
                    None => {
                        work.clear();
                        break;
                    }
                }
            } else if let Some(i) = work.find("/*") {
                match work[i..].find("*/") {
                    Some(j) => {
                        work = format!("{}{}", &work[..i], &work[i + j + 2..]);
                    }
                    None => {
                        work = work[..i].to_string();
                        in_block = true;
                        break;
                    }
                }
            } else {
                break;
            }
        }
        if let Some(i) = work.find("//") {
            work = work[..i].to_string();
        }
        out.push_str(&work);
        out.push('\n');
    }
    out
}

/// Whether a source line opens a col-4 impl method: `    fn` or a
/// visibility/qualifier-prefixed `fn` (`pub`, `pub(crate)`, `unsafe`,
/// `const`, `async`, combos). Plain `\n    fn ` misses the prefixed
/// forms and over-slices into sibling methods.
fn is_fn_decl(line: &str) -> bool {
    let t = line.trim_start();
    if line.len() - t.len() != 4 {
        return false;
    }
    for pre in ["pub(crate) ", "pub ", "unsafe ", "const ", "async "] {
        if let Some(rest) = t.strip_prefix(pre) {
            return is_fn_decl_of(rest);
        }
    }
    is_fn_decl_of(t)
}
fn is_fn_decl_of(t: &str) -> bool {
    let t = t.strip_prefix("unsafe ").unwrap_or(t);
    let t = t.strip_prefix("const ").unwrap_or(t);
    let t = t.strip_prefix("async ").unwrap_or(t);
    t.starts_with("fn ")
}

/// The body of a col-4 impl method (e.g. `    fn inject_interrupt`),
/// sliced to the next col-4 fn decl of any qualifier.
fn method_body<'a>(text: &'a str, marker: &str) -> &'a str {
    let start = text.find(marker).unwrap_or_else(|| panic!("find {marker}"));
    let rest = &text[start..];
    let mut end = rest.len();
    let mut off = 1usize;
    for line in rest[1..].lines() {
        if is_fn_decl(line) {
            end = off;
            break;
        }
        off += line.len() + 1;
    }
    &rest[..end]
}

#[test]
fn audit_doc_exists_and_pins_sha() {
    let doc = read_anchor(DOC);
    assert!(
        doc.contains("w25-audit-vm-lifecycle2"),
        "doc names its lane"
    );
    assert!(
        doc.contains(BASE_SHORT),
        "doc pins the wave1/integration tip sha it audited"
    );
    assert!(
        doc.contains("0c / 0M / 0m / 1n proven + 2 candidates"),
        "doc carries the verdict census"
    );
    assert!(
        doc.contains("F-VL2-2") && doc.contains("C-VL2-3"),
        "doc enumerates the minted finding and the last candidate"
    );
}

#[test]
fn findings_rows_present() {
    let f = read_anchor(FINDINGS);
    assert!(
        f.contains("### audit-w25-vm-lifecycle2"),
        "findings ledger carries the lane section"
    );
    let section = &f[f.find("### audit-w25-vm-lifecycle2").expect("lane section")..];
    let rows: Vec<&str> = section
        .lines()
        .filter(|l| l.starts_with("| F-VL2-"))
        .collect();
    assert_eq!(rows.len(), 1, "exactly the F-VL2-2 minted row");
    for r in &rows {
        assert!(
            r.ends_with("| OPEN |"),
            "finding row not OPEN (integrator flips): {r}"
        );
        assert!(
            r.contains("fix lane pending"),
            "finding row missing fix-lane cell: {r}"
        );
    }
}

#[test]
fn lexical_recount() {
    // Deep-walk census re-derived at the pin point.
    let total: usize = SCOPE.iter().map(|p| wc_loc(&scope_text(p))).sum();
    assert_eq!(SCOPE.len(), 5);
    assert_eq!(total, 12_359, "deep-walk census drifted");
}

#[test]
fn candidate_vl2_1_svm_init_err_discard_site() {
    // C-VL2-1 (latent hardening gap, NOT a defect): the `let _ =`
    // discard at the SVM INIT-image call is a dead-Err site today --
    // every offset in the `set_guest_init_state` chain is a
    // compile-time constant inside PAGE_SIZE, so `check_offset` /
    // `field_ptr` cannot produce the Err it swallows. Witness keeps
    // the site pinned verbatim until a hardening lane propagates it.
    let vm = strip_comments(&scope_text(VM_RS));
    let body = method_body(&vm, "fn init_vcpu_delivery(");
    assert!(
        body.contains("let _ = vmcb.set_guest_init_state()"),
        "site moved -- re-derive C-VL2-1 evidence before re-pinning"
    );
    // Honest reachability record: constant offsets only.
    let svm = strip_comments(&scope_text(SVM_RS));
    let init = method_body(&svm, "fn set_guest_init_state(");
    assert!(
        init.contains("VMCB_SAVE_CS"),
        "INIT image still constant-offset authored"
    );
}

#[test]
fn defect_vl2_2_dest_consumed_only_by_deliverable_class() {
    // F-VL2-2: `take_inject_dest` must not run on a commit class that
    // never applies `pending_dest`. A <32 (exception/reflection)
    // commit today consumes a designation meant for the next >=32
    // inject -- silently retargeting-loss for the following commit.
    // Healed shape: the designation is only consumed when the vector
    // is deliverable-class (>= 32), or an equivalent guard names it.
    let vm = strip_comments(&scope_text(VM_RS));
    let body = method_body(&vm, "fn inject_interrupt(");
    let take = body
        .find("take_inject_dest()")
        .expect("designation consume site");
    // Healed: a `vector >= 32` guard (or a `!vector < 32` conjunct)
    // brackets the consume inside this fn body.
    let guarded = body[..take].contains("vector >= 32")
        || body[..take].contains(">= 32")
        || body.contains("take_inject_dest() if");
    assert!(
        guarded,
        "heal: designation consume is gated to the deliverable commit class"
    );
}

#[test]
fn candidate_vl2_3_pause_pending_epoch_omission_site() {
    // C-VL2-3 (contract-ambiguity candidate, NOT a defect): the
    // epoch scrub enumerates delivery occupants only; `pause_pending`
    // is a host control flag whose cross-epoch persistence has no
    // normative verdict in W19 clause 5. Witness pins the omission
    // until the contract decision lands (clear it, or document it).
    let vm = strip_comments(&scope_text(VM_RS));
    let body = method_body(&vm, "fn reset_delivery_epoch(");
    assert!(
        !body.contains("pause_pending = false"),
        "epoch scrub now covers pause_pending -- resolve C-VL2-3"
    );
    assert!(
        body.contains("pending_vector.take()") && body.contains("staged_inject_tail.clear()"),
        "delivery scrub still present as enumerated"
    );
}

#[test]
fn census_cells_live() {
    // Re-derived live at the pin point; integrator re-aims on drift.
    let tracker = read_anchor(TRACKER);
    let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
    assert_eq!(
        rows,
        1_256 + 41,
        "TRACK-U `^| ` row count (+2 foreign a31 +1 corr-w25-sched-nits +1 corr-w25-u31r1-records +1 rev-corr-affinity-wake +16 foreign waves (component/virtio/cvrev/platform/avrev) +1 rev-audit-arch +1 corr-w25-cap2 +1 rev-corr-arch +1 rev-audit-cap2 +1 w25-audit-mm +1 rev-corr-cap2 +1 corr-w25-mm +1 rev-corr-mm +1 rev-audit-mm +1 w25-audit-shared +1 w25-audit-iommu2 +1 corr-w25-shared +1 w25-audit-boot-handoff2 +1 this lane)"
    );
    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    assert_eq!(
        decls,
        1_470 + 41,
        "lib.rs `^pub mod ` decls (+2 foreign a31 +1 corr-w25-sched-nits +1 corr-w25-u31r1-records +1 rev-corr-affinity-wake +16 foreign waves (component/virtio/cvrev/platform/avrev) +1 rev-audit-arch +1 corr-w25-cap2 +1 rev-corr-arch +1 rev-audit-cap2 +1 w25-audit-mm +1 rev-corr-cap2 +1 corr-w25-mm +1 rev-corr-mm +1 rev-audit-mm +1 w25-audit-shared +1 w25-audit-iommu2 +1 corr-w25-shared +1 w25-audit-boot-handoff2 +1 this lane)"
    );
    let src_dir = repo_root().join("kernel/tests/r01a-host/src");
    let mut foreign_sites = 0usize;
    let mut own_sites = 0usize;
    for e in fs::read_dir(&src_dir).expect("src dir") {
        let e = e.expect("entry");
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".rs") {
            continue;
        }
        let text = fs::read_to_string(e.path()).expect("pin file");
        let n = text.matches("fn defect_").count();
        if name == "r_w25_audit_vm_lifecycle2.rs" {
            own_sites = text.lines().filter(|l| l.starts_with("fn defect_")).count();
        } else {
            foreign_sites += n;
        }
    }
    assert_eq!(
        foreign_sites,
        1_603 + 120,
        "foreign defect_ sites census (+15 a31 +0 corr-w25-sched-nits +5 rev-corr-affinity-wake +53 component/virtio waves +1 rev-audit-arch +1 rev-corr-arch +2 rev-audit-cap2 +5 w25-audit-mm +3 rev-corr-cap2 +2 rev-corr-mm +5 w25-audit-shared +5 w25-audit-iommu2 +9 w25-audit-boot-handoff2)"
    );
    assert_eq!(own_sites, 1, "own defect_ sites census");
    // kernel/src dir_loc (records-only: unchanged by this lane).
    let kernel_src = repo_root().join("kernel/src");
    let mut dir_loc = 0usize;
    fn walk(dir: &Path, acc: &mut usize) {
        for e in fs::read_dir(dir).expect("dir") {
            let e = e.expect("entry");
            let p = e.path();
            if p.is_dir() {
                walk(&p, acc);
            } else if p.extension().is_some_and(|x| x == "rs") {
                // Newline-byte count == `wc -l` (the census method);
                // .lines() would add one for unterminated EOF tails.
                *acc += fs::read(&p)
                    .expect("rs")
                    .iter()
                    .filter(|b| **b == b'\n')
                    .count();
            }
        }
    }
    walk(&kernel_src, &mut dir_loc);
    // +49 foreign production drift from the corr-w25-ld2-residues heal
    // merge (a31b80b39, loader files), +140 from the
    // corr-w25-sched-nits heal merge (185e6acc2, sched files), and
    // +304 from the component/virtio heal merges (b28d9e34f..01b2439a,
    // component/{collection,consumer,ustar,validator}.rs +
    // virtio/{handoff,transport}.rs + queue/packed/chain.rs) -- all
    // outside this lane's records.
    assert_eq!(
        dir_loc,
        175_269 + 49 + 140 + 304 + 63 + 64 + 115 + 68,
        "kernel/src dir_loc census (+49 ld2 +140 sched-nits +304 component/virtio +115 corr-w25-cap2 space.rs +68 corr-w25-mm foreign heals)"
    );
}

#[test]
fn frozen_window_is_records_only() {
    // BASE..LANE_HEAD production diff must be empty; the lane's own
    // records files are the only admitted surfaces. Verified via git.
    let root = repo_root();
    let out = std::process::Command::new("git")
        .args(["-C"])
        .arg(&root)
        .args(["diff", "--name-only", &format!("{BASE}..{LANE_HEAD}")])
        .output()
        .expect("git diff");
    assert!(
        out.status.success(),
        "git diff {BASE}..{LANE_HEAD} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let names = String::from_utf8_lossy(&out.stdout);
    let allow = [DOC, FINDINGS, TRACKER, LIB, GITIGNORE, SELF_RS];
    for line in names.lines() {
        let ok = allow.contains(&line)
            || line.starts_with("kernel/logs/w25-audit-vm-lifecycle2/")
            || line == "kernel/logs/solo-integration/w25-audit-vm-lifecycle2.cmd.txt";
        assert!(ok, "window carried non-records path: {line}");
    }
}

#[test]
fn lib_admits_seated() {
    let lib = read_anchor(LIB);
    assert!(
        lib.contains("pub mod r_w25_audit_vm_lifecycle2;"),
        "END decl missing"
    );
    assert!(
        lib.contains("\"r_w25_audit_vm_lifecycle2\""),
        "MODS seat missing"
    );
    assert!(
        lib.contains("| audit-w25-vm-lifecycle2 |"),
        "ROWS seat missing"
    );
}

#[test]
fn tracker_row_present() {
    let tracker = read_anchor(TRACKER);
    assert!(
        tracker.contains("| audit-w25-vm-lifecycle2 |"),
        "TRACK-U END row missing"
    );
}

#[test]
fn gitignore_negations_present() {
    let gi = read_anchor(GITIGNORE);
    assert!(
        gi.contains("!kernel/logs/w25-audit-vm-lifecycle2/"),
        "evidence negation missing"
    );
    assert!(
        gi.contains("!kernel/logs/solo-integration/w25-audit-vm-lifecycle2.cmd.txt"),
        "sidecar negation missing"
    );
}

#[test]
fn no_conflict_markers_own_files() {
    for path in [DOC, FINDINGS, TRACKER, LIB, SELF_RS] {
        let text = read_anchor(path);
        for marker in ["<<<<<<<", "=======", ">>>>>>>", "|||||||"] {
            let hit = text.lines().any(|l| l.starts_with(marker));
            assert!(!hit, "conflict marker {marker} in {path}");
        }
    }
}

#[test]
fn own_files_us_ascii() {
    for path in [DOC, SELF_RS] {
        let text = read_anchor(path);
        assert!(text.is_ascii(), "{path} carries non-ASCII bytes");
    }
}
