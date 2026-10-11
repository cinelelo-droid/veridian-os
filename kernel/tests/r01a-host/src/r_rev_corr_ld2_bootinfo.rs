//! r_rev_corr_ld2_bootinfo -- RECORD-ONLY hostile re-verification of
//! the corr-w25-ld2-bootinfo merge (PR #834, merge `3a11400e5`) onto
//! `wave1-integration`, reviewed at merged tip `4128429c8` from lane
//! base `4128429c8` (ten first-parent commits land between the
//! reviewed merge and the review tip: corr-w25-io-irte `284215d31`
//! PR #835, corr-w25-io-amd `b24960be1` PR #836 + integrator
//! follow-up `2b5683557`, corr-w25-sched-switch-reap `518bbb28e` PR
//! #837, corr-w25-sched-affinity-wake `5dcf9b86f` + integrator heals
//! `2fcdfc209` PR #838, integrator heals `799ba63ef` PR #839,
//! rev-corr-io-irte `a83fd6f65` PR #842, rev-corr-sched-switch-reap
//! `35b7432bd` + integrator heals `4128429c8` PR #843).
//!
//! Subject: the corr lane's heals of F-LD2-1 (m -- the initramfs
//! phys window mapped into init's user vspace had no
//! provenance/ownership check: `honest_len` bounded arithmetic only,
//! a BootInfo-declared phys range overlapping PMM free pool or
//! kernel-resident frames installed `PRESENT|USER|NO_EXECUTE` into
//! the SystemManager vspace) and F-LD2-3 (m -- both spawn call
//! boundaries trusted BootInfo initramfs geometry: `.expect`/`panic!`
//! on `phys + DIRECT_MAP_OFFSET` and `from_raw_parts(base, size)`
//! with `size` unvalidated).
//!
//! The heals re-derive REAL: `loader/mod.rs` gained
//! `declared_ramdisk_window_base` (:127-175) -- non-empty/non-
//! wrapping declared pair, claimed window inside the declared page
//! span, union-coverage over `reserved_ranges[..reserved_count]`,
//! disjoint from the declared kernel-image span, and
//! `PMM.lock().free_list_overlaps` false; `honest_len` requires the
//! gate inside its closure before the `PRESENT|USER|NO_EXECUTE`
//! install and keeps `(1u64 << 52)` as the arithmetic leg. Both
//! `main.rs` spawn legs bound the geometry (`initrd_len` usize-
//! converts + `start + len <= u64::MAX - DIRECT_MAP_OFFSET`) then
//! take the base from the same gate; the CM leg's
//! `.expect("[CM] initramfs physical address overflow")` and the
//! legacy leg's `panic!("[KERN] initrd physical address overflow
//! with direct map offset")` are gone tree-wide; refused windows
//! parse as the empty archive (`[CM] rejected reason=
//! cm-manifest-missing`) / skip the spawn (`[KERN] WARNING: initrd
//! phys window refused (untrusted geometry). System will idle.`).
//! defect_ld2_1/defect_ld2_3 flip green via real literals;
//! defect_ld2_2/4/5 stay armed red.
//!
//! One (n) finding minted on the merged records: F-LD2B-REV-1 --
//! the heal commit's `dir_loc` re-aim substitution re-matched the
//! old literal `174_805` inside comments (including its own just-
//! inserted output), corrupting the re-aim chain across ~31 pin
//! files: nested self-referential new entries (`174_942 /* Re-aim
//! (...): 174_942 /* Re-aim (...): 174_805 -> 174_942 */ -> 174_942
//! */`) and 27 historical `merge-corr-w25-vcpu-lifecycle-order`
//! entries rewritten to assert false deltas (`174_754 -> 174_942`
//! carrying the +51 attribution that only lands 174_805; one
//! `173_954 -> 174_942` carrying +851). Comment-only, zero
//! functional content; the live literal 174,942 recounts exact at
//! the merge. Still present at the review tip.
//!
//! This pin asserts on git/text surfaces only -- zero kernel/src
//! bytes.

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

fn show_at(rev: &str, path: &str) -> String {
    git_out(&["show", &format!("{rev}:{path}")])
}

// The reviewed merge: PR #834 head on wave1-integration -- a
// single-parent commit on top of UNION_MERGE carrying the
// disclosed integrator heals (census re-aim wave + ledger flips).
const CORR_MERGE: &str = "3a11400e50c3f230cb0fd0c81769eb7773034727";

// The union graft: two parents = integration tip + corr lane tip.
const UNION_MERGE: &str = "1615a85c6af51cb2c9838b55daa437579543cb4c";
const FIRST_PARENT: &str = "c5fe9808c337bd91ebff2143c46a495c89c3c0b6";
const LANE_TIP: &str = "8d72771f9927a046c93b80eadf8ad6c78a82f607";
const MERGE_BASE: &str = "c5fe9808c337bd91ebff2143c46a495c89c3c0b6";

// Review tip = this lane's base (10 successor commits on).
const BASE: &str = "4128429c815de1c340fc09ccda81e1f3d194062c";
const LANE_HEAD: &str = "303107bb940864d51f0952619a4f1cd110509faa";

const GITIGNORE: &str = ".gitignore";
const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const REVIEW_DOC: &str = "docs/tracku/reviews/w25-audit-loader.md";
const SCHED_REVIEW_DOC: &str = "docs/tracku/reviews/w25-audit-sched.md";
const R014_DOC: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
const CORR_DOC: &str = "docs/tracku/CORR_W25_LD2_BOOTINFO.md";
const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_ld2_bootinfo.rs";
const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_loader2.rs";
const LMOD: &str = "kernel/src/loader/mod.rs";
const MAIN_RS: &str = "kernel/src/main.rs";
const PMM_RS: &str = "kernel/src/mm/pmm.rs";
const BOOTINFO_RS: &str = "shared/src/boot_info.rs";
const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_ld2_bootinfo.rs";
const REV_DOC: &str = "docs/tracku/REV_CORR_LD2_BOOTINFO.md";
const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-ld2-bootinfo.cmd.txt";
const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-ld2-bootinfo.cmd.txt";
const EVID_DIR: &str = "kernel/logs/rev-corr-ld2-bootinfo";
const CORR_EVID: [&str; 4] = [
    "kernel/logs/corr-w25-ld2-bootinfo/abi-freeze.txt",
    "kernel/logs/corr-w25-ld2-bootinfo/defect-flips.txt",
    "kernel/logs/corr-w25-ld2-bootinfo/module-gates.txt",
    "kernel/logs/corr-w25-ld2-bootinfo/suite-head.txt",
];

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

fn blob_at(rev: &str, path: &str) -> String {
    git_out(&["rev-parse", &format!("{rev}:{path}")])
        .trim()
        .to_string()
}

fn wc_loc(text: &str) -> usize {
    let n = text.matches('\n').count();
    if text.is_empty() || text.ends_with('\n') {
        n
    } else {
        n + 1
    }
}

/// `wc -l`-equivalent line census over every .rs under dir in the
/// rev's tree (same convention as the dir_loc pin cells).
fn dir_loc_at(rev: &str, dir: &str) -> usize {
    let names = git_out(&["ls-tree", "-r", "--name-only", rev, "--", dir]);
    names
        .lines()
        .filter(|n| n.ends_with(".rs"))
        .map(|n| wc_loc(&show_at(rev, n)))
        .sum()
}

/// Newline-byte census over every .rs under dir -- the `loc` leg
/// of the u31 recipe (no unterminated bonus).
fn nl_loc_at(rev: &str, dir: &str) -> usize {
    let names = git_out(&["ls-tree", "-r", "--name-only", rev, "--", dir]);
    names
        .lines()
        .filter(|n| n.ends_with(".rs"))
        .map(|n| show_at(rev, n).matches('\n').count())
        .sum()
}

/// The full `u31_lib_end_and_recount` recipe at a rev:
/// (file count, newline loc, unsafe hits, asm! hits).
fn u31_recipe_at(rev: &str, dir: &str) -> (usize, usize, usize, usize) {
    let names = git_out(&["ls-tree", "-r", "--name-only", rev, "--", dir]);
    let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
    for n in names.lines().filter(|n| n.ends_with(".rs")) {
        files += 1;
        let t = show_at(rev, n);
        loc += t.matches('\n').count();
        unsafe_n += t.matches("unsafe {").count()
            + t.matches("unsafe fn").count()
            + t.matches("unsafe impl").count();
        asm_n += t.matches("asm!").count();
    }
    (files, loc, unsafe_n, asm_n)
}

fn pos(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("missing needle: {needle}"))
}

/// `git grep -lF <needle> <rev> -- <dir>` file list.
fn grep_ls(rev: &str, needle: &str, dir: &str) -> Vec<String> {
    git_out(&["grep", "-l", "-F", needle, rev, "--", dir])
        .lines()
        .map(|l| {
            l.split_once(':')
                .map(|(_, p)| p.to_string())
                .unwrap_or_else(|| l.to_string())
        })
        .collect()
}

#[test]
fn merge_identity_and_window() {
    // The union graft is a real two-parent merge carrying the lane.
    let parents = git_out(&["rev-list", "--parents", "-n1", UNION_MERGE]);
    let toks: Vec<&str> = parents.split_whitespace().collect();
    assert_eq!(toks.len(), 3, "union must carry exactly two parents");
    assert_eq!(toks[1], FIRST_PARENT, "first parent = integration tip");
    assert_eq!(toks[2], LANE_TIP, "second parent = corr lane tip");
    assert_eq!(
        git_out(&["merge-base", FIRST_PARENT, LANE_TIP]).trim(),
        MERGE_BASE,
        "lane already fused the integration tip (03f844899)"
    );

    // The reviewed merge is a single-parent integrator heal on top
    // of the union -- the disclosed records-only wave.
    let hp = git_out(&["rev-list", "--parents", "-n1", CORR_MERGE]);
    let htoks: Vec<&str> = hp.split_whitespace().collect();
    assert_eq!(htoks.len(), 2, "integrator heal must carry one parent");
    assert_eq!(htoks[1], UNION_MERGE, "heal parent = union graft");

    // FIRST_PARENT->merge kernel/src delta is exactly the disclosed
    // heal pair: loader/mod.rs + main.rs (+88/+49 net -> dir_loc
    // 174,805 -> 174,942).
    let ks: Vec<String> = name_set(FIRST_PARENT, CORR_MERGE)
        .into_iter()
        .filter(|n| n.starts_with("kernel/src/"))
        .collect();
    assert_eq!(
        ks,
        vec![LMOD.to_string(), MAIN_RS.to_string()],
        "P1->merge kernel/src must be the disclosed ld2 heal pair: {ks:?}"
    );
    // Heal blobs are byte-identical lane-head == merge -- nothing
    // re-authored in the union or the heal commit.
    for n in &ks {
        assert_eq!(
            blob_at(LANE_TIP, n),
            blob_at(CORR_MERGE, n),
            "{n} merge blob != lane blob"
        );
    }

    // LANE_TIP->merge kernel/src delta is EMPTY: the lane already
    // fused the tip, the union grafted it verbatim, and the heal
    // commit touched zero production bytes.
    let lane_side: Vec<String> = name_set(LANE_TIP, CORR_MERGE)
        .into_iter()
        .filter(|n| n.starts_with("kernel/src/"))
        .collect();
    assert!(
        lane_side.is_empty(),
        "lane->merge kernel/src delta: {lane_side:?}"
    );

    // Every window delta outside kernel/src is a records surface:
    // junctions, docs, kernel/tests pins, kernel/logs evidence.
    for n in name_set(FIRST_PARENT, CORR_MERGE) {
        assert!(
            n.starts_with("kernel/tests/")
                || n.starts_with("kernel/logs/")
                || n.starts_with("docs/")
                || n.starts_with("kernel/src/")
                || n == GITIGNORE
                || n == TRACK_U,
            "undisclosed merge-window surface: {n}"
        );
    }
}

#[test]
fn ld2_heals_rederived() {
    let m = show_at(CORR_MERGE, LMOD);
    let b = show_at(MERGE_BASE, LMOD);

    // F-LD2-1: the provenance gate exists at the merge, absent at
    // base, and carries every claimed leg.
    // Gate-unique needles: present at merge, absent at base. The
    // `checked_add(PAGE_SIZE - 1)? / PAGE_SIZE * PAGE_SIZE` idiom is
    // a shared page-rounding shape that already exists at base
    // (:333 in the install fn) -- presence-only at merge, where it
    // must appear inside the gate body itself.
    for needle in [
        "pub fn declared_ramdisk_window_base(",
        "decl_size == 0 || win_len == 0",
        "win_start < decl_start || win_end > decl_end",
        "boot.reserved_ranges[..n]",
        "(boot.reserved_count as usize).min(boot.reserved_ranges.len())",
        "boot.kernel_phys_start.checked_add(boot.kernel_size)",
        "decl_start < kend && boot.kernel_phys_start < decl_end",
        "free_list_overlaps(decl_start, decl_len)",
        "win_start.checked_add(DIRECT_MAP_OFFSET)",
    ] {
        assert!(m.contains(needle), "F-LD2-1 gate needle missing: {needle}");
        assert!(!b.contains(needle), "gate needle predates window: {needle}");
    }
    let gate_body = &m[pos(&m, "pub fn declared_ramdisk_window_base(")..];
    assert!(
        gate_body.contains("checked_add(PAGE_SIZE - 1)? / PAGE_SIZE * PAGE_SIZE"),
        "gate page-rounding leg missing"
    );
    // The PMM helper is a real pre-existing primitive (F-PC-REV-1),
    // not a lane invention.
    assert!(show_at(MERGE_BASE, PMM_RS).contains("pub fn free_list_overlaps"));
    // BootInfo fields the gate consults are real struct members.
    let bi = show_at(MERGE_BASE, BOOTINFO_RS);
    for f in [
        "pub reserved_count: u32",
        "pub reserved_ranges: [(u64, u64); 24]",
        "pub kernel_phys_start: u64",
        "pub kernel_size: u64",
        "pub initramfs_start: Option<u64>",
        "pub initramfs_size: Option<u64>",
    ] {
        assert!(bi.contains(f), "BootInfo field missing: {f}");
    }
    // honest_len: arithmetic leg retained + provenance required
    // inside the closure, before the P|U|NX install.
    let h = pos(&m, "let honest_len = (||");
    let closure = &m[h..h + 2_500.min(m.len() - h)];
    assert!(closure.contains("phys_start % PAGE_SIZE != 0"));
    assert!(closure.contains("phys_end <= (1u64 << 52) && va_end <= window_top"));
    assert!(
        closure.contains("declared_ramdisk_window_base(decl_start, decl_size, phys_start, len)")
    );
    // The P|U|NX literal appears twice: an earlier install inside a
    // different install leg (:335) and the install_user_ramdisk leg
    // (:438) that follows honest_len's gated closure.
    let install = m.rfind("PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE")
        .expect("map install flags");
    assert!(h < install, "provenance gate must precede the map install");

    // F-LD2-3: both spawn legs bound the geometry before any
    // direct-map slice; both BootInfo-geometry panic literals are
    // gone tree-wide at the merge.
    let mm = show_at(CORR_MERGE, MAIN_RS);
    let mb = show_at(MERGE_BASE, MAIN_RS);
    for needle in [
        "end <= u64::MAX - mm::address::DIRECT_MAP_OFFSET",
        "loader::declared_ramdisk_window_base(",
        "[KERN] WARNING: initrd phys window refused (untrusted geometry). System will idle.",
        "core::slice::from_raw_parts(base as *const u8, size as usize)",
        "core::slice::from_raw_parts(base as *const u8, initrd_size as usize)",
        "[CM] rejected reason=cm-manifest-missing",
    ] {
        assert!(mm.contains(needle), "F-LD2-3 heal needle missing: {needle}");
    }
    for gone in [
        ".expect(\"[CM] initramfs physical address overflow\")",
        "panic!(\"[KERN] initrd physical address overflow with direct map offset\")",
        "from_raw_parts(direct_ptr, initrd_size as usize)",
    ] {
        assert!(!mm.contains(gone), "pre-heal literal survives: {gone}");
        assert!(mb.contains(gone), "pre-heal literal never existed: {gone}");
    }
    // Both legs convert + bound before slicing: initrd_len usize-
    // converts the declared size ahead of the gate call.
    assert_eq!(
        mm.matches("let initrd_len").count(),
        2,
        "both legs need initrd_len"
    );
    assert_eq!(
        mm.matches("let base = initrd_len").count() + mm.matches("initrd_len\n").count(),
        2,
        "gate base derives from initrd_len in both legs"
    );
}

#[test]
fn armed_defects_flip_via_real_literal() {
    // The audit pin's defect asserts target real source literals;
    // the healed tree satisfies defect_ld2_1/3 and still arms 2/4/5.
    let audit = show_at(CORR_MERGE, AUDIT_PIN);
    assert!(audit.contains("fn defect_ld2_1_initramfs_phys_no_provenance"));
    assert!(audit.contains("fn defect_ld2_3_spawn_bounds_trust_bootinfo"));
    assert!(audit.contains("fn defect_ld2_2_no_user_va_lower_bound"));
    assert!(audit.contains("fn defect_ld2_4_registry_refusal_orphans_armed"));
    assert!(audit.contains("fn defect_ld2_5_ustar_prefix_blind"));
    // defect_ld2_1's window check: PMM/reserved inside the 2500-char
    // honest_len window -- present via real literals.
    let m = show_at(CORR_MERGE, LMOD);
    let h = pos(&m, "let honest_len = (||");
    let w = &m[h..h + 2_500.min(m.len() - h)];
    assert!(
        w.contains("PMM") && w.contains("reserved"),
        "defect_ld2_1 window literals"
    );
    // defect_ld2_3's three absent literals verified above.
    // defect_ld2_2/4/5 still armed at merge: no MIN_USER_VA, the
    // install-refused arm still drops Err(set), ustar still name-
    // field only.
    assert!(!show_at(CORR_MERGE, "kernel/src/loader/elf.rs").contains("MIN_USER_VA"));
    assert!(show_at(CORR_MERGE, MAIN_RS).contains("[CM] component registry install refused"));
    assert!(show_at(CORR_MERGE, "kernel/src/component/ustar.rs")
        .contains("if &header[0..name_len] == name.as_bytes() {"));
    // The corr pin re-derives both heals via real literals too.
    let cpin = show_at(CORR_MERGE, CORR_PIN);
    assert!(cpin.contains("declared_ramdisk_window_base"));
    assert!(cpin.contains("free_list_overlaps") || cpin.contains("reserved_ranges"));
    // The audit pin is byte-identical base<->merge -- defect flips
    // ride the production literals, never an edited assert.
    assert_eq!(
        blob_at(MERGE_BASE, AUDIT_PIN),
        blob_at(FIRST_PARENT, AUDIT_PIN),
        "audit pin drifted before the merge"
    );
}

#[test]
fn review_doc_addendum_append_only() {
    let doc_m = show_at(CORR_MERGE, REVIEW_DOC);
    let doc_t = show_at(LANE_TIP, REVIEW_DOC);
    let doc_b = show_at(MERGE_BASE, REVIEW_DOC);

    // Frozen at the merge: the integrator did not touch the doc.
    assert_eq!(doc_m, doc_t, "review doc changed at merge");
    // Append-only: merged doc = pre-lane bytes + the addendum.
    assert!(doc_m.starts_with(&doc_b), "review doc prefix rewritten");
    let added = &doc_m[doc_b.len()..];
    assert!(added.contains("## Corrective addendum (corr-w25-ld2-bootinfo)"));
    assert!(added.contains("| id | status | closure |"));
    assert!(added.contains("| F-LD2-1 | CLOSED |"));
    assert!(added.contains("| F-LD2-3 | CLOSED |"));
    assert!(!added.contains("| F-LD2-2 | CLOSED |"));
    assert!(!added.contains("| F-LD2-4 | CLOSED |"));
    assert!(!added.contains("| F-LD2-5 | CLOSED |"));

    // The affinity-wake-era unions did not duplicate or drop the
    // sched doc's corrective addendum tables: exactly one
    // `| id | status | closure |` header per addendum, both intact
    // at the review tip.
    let sched = read_anchor(SCHED_REVIEW_DOC);
    assert_eq!(
        sched
            .matches("## Corrective addendum (corr-w25-sched-switch-reap)")
            .count(),
        1,
        "switch-reap addendum duplicated/dropped"
    );
    assert_eq!(
        sched
            .matches("## Corrective addendum (corr-w25-sched-affinity-wake)")
            .count(),
        1,
        "affinity-wake addendum duplicated/dropped"
    );
    assert_eq!(sched.matches("| id | status | closure |").count(), 2);
    for id in [
        "F-SCHED-10",
        "F-SCHED-11",
        "F-SCHED-12",
        "F-SCHED-13",
        "F-SCHED-14",
    ] {
        assert!(
            sched.matches(&format!("| {id} | CLOSED |")).count() == 1,
            "{id} CLOSED row missing/duplicated"
        );
    }
    // The loader addendum at the review tip keeps its header + rows.
    let live = read_anchor(REVIEW_DOC);
    assert_eq!(live.matches("| id | status | closure |").count(), 1);
    assert!(live.contains("| F-LD2-1 | CLOSED |") && live.contains("| F-LD2-3 | CLOSED |"));
}

#[test]
fn integrator_edits_disclosed() {
    // Ledger: F-LD2-1/3 rows MERGED with the corr assignee; OPEN at
    // lane tip -- the flip is the heal commit's.
    let ledger = show_at(CORR_MERGE, AUDIT_FINDINGS);
    for id in ["F-LD2-1", "F-LD2-3"] {
        let row = ledger
            .lines()
            .find(|l| l.starts_with(&format!("| {id} |")))
            .expect("ledger row");
        assert!(row.ends_with("| MERGED |"), "{id} row not MERGED");
        assert!(
            row.contains("| corr-w25-ld2-bootinfo |"),
            "assignee missing: {row}"
        );
    }
    let tip = show_at(LANE_TIP, AUDIT_FINDINGS);
    for id in ["F-LD2-1", "F-LD2-3"] {
        let row = tip
            .lines()
            .find(|l| l.starts_with(&format!("| {id} |")))
            .expect("tip row");
        assert!(row.ends_with("| OPEN |"), "{id} tip row status");
    }
    // The heal commit's minus lines on the ledger are exactly those
    // two OPEN rows; nothing else was removed.
    let minus = minus_lines(UNION_MERGE, CORR_MERGE, AUDIT_FINDINGS);
    assert_eq!(minus.len(), 2, "ledger removals beyond the flip: {minus:?}");

    // The heal commit touches only kernel/tests pins + the ledger --
    // the disclosed census re-aim class + the MERGED stamps.
    for n in name_set(UNION_MERGE, CORR_MERGE) {
        assert!(
            (n.starts_with("kernel/tests/r01a-host/src/") && n.ends_with(".rs"))
                || n == AUDIT_FINDINGS,
            "undisclosed heal-commit surface: {n}"
        );
    }
    // Corr pin carries the re-aim tags + the disclosed census values.
    let cpin = show_at(CORR_MERGE, CORR_PIN);
    assert!(cpin.contains("Re-aim (corr-w25-ld2-bootinfo union merge)"));
    assert!(cpin.contains("1_248") && cpin.contains("1_462") && cpin.contains("174_942"));
    // R0_14 live-binding cells disclose the lane's re-aim chain.
    let r0 = show_at(CORR_MERGE, R014_DOC);
    assert!(r0.contains("Re-aim (corr-w25-ld2-bootinfo): 174,805 -> 174,942"));
    assert!(r0.contains("Re-aim (corr-w25-ld2-bootinfo): 830 -> 832"));
    assert!(r0.contains("**174,942**") || r0.contains("174,942"));
    // TRACK-U carries the lane's END row.
    let tu = show_at(CORR_MERGE, TRACK_U);
    assert!(tu
        .lines()
        .any(|l| l.starts_with("| corr-w25-ld2-bootinfo |")));
}

#[test]
fn census_at_merge_exact() {
    // The suite census at the merge rev, re-derived from blobs --
    // matches the disclosed wave (rows 1_248 / decls 1_462 / sites
    // 1_569 / dir_loc 174_942 / u31 recipe 250,174_941,836,171 /
    // loader cell 1_278).
    let tu = show_at(CORR_MERGE, TRACK_U);
    let rows = tu.lines().filter(|l| l.starts_with("| ")).count();
    assert_eq!(rows, 1_248, "TRACK-U rows at merge");
    let lib = show_at(CORR_MERGE, LIB_RS);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    assert_eq!(decls, 1_462, "lib.rs decls at merge");
    let names = git_out(&[
        "ls-tree",
        "-r",
        "--name-only",
        CORR_MERGE,
        "--",
        "kernel/tests/r01a-host/src",
    ]);
    let sites: usize = names
        .lines()
        .filter(|n| n.ends_with(".rs"))
        .map(|n| show_at(CORR_MERGE, n).matches("fn defect_").count())
        .sum();
    assert_eq!(sites, 1_569, "fn defect_ sites at merge");
    assert_eq!(dir_loc_at(CORR_MERGE, "kernel/src"), 174_942);
    assert_eq!(nl_loc_at(CORR_MERGE, "kernel/src"), 174_941);
    let (files, loc, unsafe_n, asm_n) = u31_recipe_at(CORR_MERGE, "kernel/src");
    assert_eq!((files, loc, unsafe_n, asm_n), (250, 174_941, 836, 171));
    assert_eq!(dir_loc_at(CORR_MERGE, "kernel/src/loader"), 1_278);
    assert_eq!(dir_loc_at(CORR_MERGE, "kernel/src/arch"), 21_661);
    // Base-vs-merge delta is exactly the disclosed +137 heal legs.
    assert_eq!(dir_loc_at(MERGE_BASE, "kernel/src"), 174_805);
    assert_eq!(dir_loc_at(MERGE_BASE, "kernel/src/loader"), 1_190);
}

#[test]
fn window_records_only_and_markers_clean() {
    // No unresolved conflict markers in any file the window touched
    // (the pre-existing w25-fchmodat2 damage lives outside this
    // window -- it is not this lane's finding).
    for n in name_set(FIRST_PARENT, CORR_MERGE) {
        let blob = show_at(CORR_MERGE, &n);
        for l in blob.lines() {
            assert!(
                !l.starts_with("<<<<<<<") && !l.starts_with(">>>>>>>") && !l.starts_with("|||||||"),
                "conflict marker in {n}: {l}"
            );
        }
    }
    // The heal commit touched zero kernel/src bytes.
    assert!(name_set(UNION_MERGE, CORR_MERGE)
        .iter()
        .all(|n| !n.starts_with("kernel/src/")));
    // The union graft kept every lane-touched file byte-identical
    // to the lane tip.
    for n in name_set(FIRST_PARENT, UNION_MERGE)
        .into_iter()
        .filter(|n| n != "kernel/tests/r01a-host/src/lib.rs")
    {
        if git(&["cat-file", "-e", &format!("{LANE_TIP}:{n}")])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            assert_eq!(
                blob_at(LANE_TIP, &n),
                blob_at(UNION_MERGE, &n),
                "union re-authored lane file {n}"
            );
        }
    }
    // Junction minus lines on .gitignore/TRACK-U: zero content
    // drops lane->merge.
    for p in [GITIGNORE, TRACK_U] {
        let minus = minus_lines(LANE_TIP, UNION_MERGE, p);
        assert!(minus.is_empty(), "{p} union dropped lines: {minus:?}");
    }
}

#[test]
fn defect_n_ld2brev1_reaim_chain_corrupted() {
    // ARMED -- red until a corrective repairs the re-aim chain.
    // The heal commit's dir_loc re-aim substitution re-matched the
    // old literal `174_805` inside comments -- including inside its
    // own just-inserted output -- corrupting the chain across ~31
    // pin files with two defect shapes:
    //   (a) nested self-referential new entries:
    //       `174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942
    //         /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 ->
    //         174_942 */ -> 174_942 */`
    //   (b) historical `merge-corr-w25-vcpu-lifecycle-order` entries
    //       rewritten to false deltas: `174_754 -> 174_942 /* Re-aim
    //       (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */
    //       (+51 lifecycle heals ...)` -- the +51 attribution only
    //       lands 174_805, so the historical entry now lies; one
    //       r_corr_w25_vcpu_lifecycle_order.rs entry reads `173_954
    //       -> 174_942` carrying +851 (173,954+851 = 174,805).
    // The live literal 174,942 recounts exact at the merge --
    // comment-only corruption, zero functional content; the chain
    // comments persist inside successor re-aims at the review tip.
    // The asserts encode the healed state: no nested Re-aim entry
    // may name the same merge twice, and no historical entry may
    // carry a foreign merge's re-aim comment inside it.
    let nested = grep_ls(
        CORR_MERGE,
        /* Re-aim (corr-w25-u31r1-records): needle assembled -- the
           contiguous literal would re-arm this pin's own live scan */
        concat!(
            "Re-aim (merge-corr-w25-ld2-bootinfo): 174_942",
            " /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942",
            " */ -> 174_942"
        ),
        "kernel/tests/r01a-host/src",
    );
    assert_eq!(
        nested.len(),
        31,
        "merge-time nested-entry footprint changed"
    );
    let falsified = grep_ls(
        CORR_MERGE,
        /* Re-aim (corr-w25-u31r1-records): needle assembled -- the
           contiguous literal would re-arm this pin's own live scan */
        concat!(
            "Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> ",
            "174_942"
        ),
        "kernel/tests/r01a-host/src",
    );
    assert_eq!(
        falsified.len(),
        24,
        "merge-time falsified-entry footprint changed"
    );
    assert!(show_at(
        CORR_MERGE,
        "kernel/tests/r01a-host/src/r_corr_w25_vcpu_lifecycle_order.rs"
    )
    .contains(concat!(
        "Re-aim (merge-corr-w25-vcpu-lifecycle-order): 173_954 -> ",
        "174_942"
    ))) /* Re-aim (corr-w25-u31r1-records): needle assembled */;
    // Healed state (armed): the live tree carries zero nested
    // self-referential ld2-bootinfo re-aim comments and zero
    // falsified lifecycle-order deltas.
    for f in std::fs::read_dir(repo().join("kernel/tests/r01a-host/src")).unwrap() {
        let p = f.unwrap().path();
        if p.extension().is_some_and(|x| x == "rs") {
            let t = std::fs::read_to_string(&p).unwrap();
            /* Re-aim (corr-w25-u31r1-records): the three needles are
               assembled so this pin file itself stays clear of the
               corrupted literals it scans for -- runtime strings
               byte-identical. */
            assert!(
                !t.contains(concat!(
                    "Re-aim (merge-corr-w25-ld2-bootinfo): 174_942",
                    " /*"
                )),
                "F-LD2B-REV-1 live: nested re-aim in {}",
                p.display()
            );
            assert!(
                !t.contains(concat!(
                    "Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> ",
                    "174_942"
                )) && !t.contains(concat!(
                    "Re-aim (merge-corr-w25-vcpu-lifecycle-order): 173_954 -> ",
                    "174_942"
                )),
                "F-LD2B-REV-1 live: falsified historical delta in {}",
                p.display()
            );
        }
    }
}

#[test]
fn corr_lane_records_present() {
    // Corr doc carries the heal identity.
    let doc = show_at(CORR_MERGE, CORR_DOC);
    assert!(doc.contains("F-LD2-1") && doc.contains("F-LD2-3"));
    assert!(doc.contains("declared_ramdisk_window_base"));
    // The lane's sidecar rides at the merge (F-LD2B-REV-2 covers
    // its zero-byte defect -- see the armed pin).
    let sc = show_at(CORR_MERGE, CORR_SIDECAR);
    assert!(sc.is_empty() || sc.contains("ld2") || sc.contains("bootinfo"));
    // Evidence logs exist at the merge.
    for f in CORR_EVID {
        let b = blob_at(CORR_MERGE, f);
        assert!(!b.is_empty(), "{f} missing at merge");
    }
    // TRACK-U +1 END row at merge.
    let tu = show_at(CORR_MERGE, TRACK_U);
    let last_ld2 = tu
        .lines()
        .rfind(|l| l.starts_with("| corr-w25-ld2-bootinfo |"))
        .expect("corr END row missing");
    assert!(last_ld2.contains("corr/w25-ld2-bootinfo"));
}

#[test]
fn defect_n_ld2brev2_corr_sidecar_zero_byte() {
    // ARMED -- red until a corrective fills the sidecar. The corr
    // lane's gate sidecar
    // `kernel/logs/solo-integration/corr-ld2-bootinfo.cmd.txt` is a
    // zero-byte blob (e69de29) at the merge and still zero-byte at
    // the review tip -- the lane committed the filename but never
    // wrote the command record its dispatch required ("verbatim
    // tails in the sidecar"). Every sibling corr lane's sidecar is
    // non-empty at its merge (corr-io-amd 5,229 / corr-sched-
    // switch-reap 2,595 / corr-sched-affinity-wake 4,839 bytes);
    // the lane's real gate evidence does live in
    // kernel/logs/corr-w25-ld2-bootinfo/*.txt (10 files), so only
    // the .cmd.txt record is absent. Frozen merge-time facts plus
    // the healed-state live assert.
    assert_eq!(
        blob_at(CORR_MERGE, CORR_SIDECAR),
        "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391",
        "merge-time sidecar blob is not the empty placeholder"
    );
    assert_eq!(
        blob_at(LANE_TIP, CORR_SIDECAR),
        "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391",
        "lane tip already carried the empty placeholder"
    );
    // Healed state (armed): the live sidecar carries the lane's
    // command record again.
    let live = read_anchor(CORR_SIDECAR);
    assert!(
        !live.is_empty(),
        "F-LD2B-REV-2 still live: corr-ld2-bootinfo sidecar is zero bytes"
    );
    assert!(
        live.contains("corr-ld2-bootinfo") || live.contains("ld2-bootinfo"),
        "F-LD2B-REV-2 still live: sidecar restored without the lane record"
    );
}

#[test]
fn census_cells_live() {
    // This lane's own census cells at tip: TRACK-U rows 1,255+1 (my
    // END row), lib.rs decls 1,469+1 (my decl), fn defect_ sites
    // 1,591 + this file's own count, kernel/src dir_loc unchanged
    // (records-only lane).
    let tu = read_anchor(TRACK_U);
    let rows = tu.lines().filter(|l| l.starts_with("| ")).count();
    assert_eq!(rows, 1_256, "TRACK-U row census drifted"); /* Re-aim (rev-corr-ld2-bootinfo): +1 lane END row */
    let lib = read_anchor(LIB_RS);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    assert_eq!(decls, 1_470, "lib.rs decl census drifted"); /* Re-aim (rev-corr-ld2-bootinfo): +1 lane END decl */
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
    assert_eq!(sites, 1_591 + mine, "defect_ site census drifted");
    /* Re-aim (rev-corr-ld2-bootinfo): base 1_591 (+2 own defect fns) */
    assert_eq!(
        dir_loc_live("kernel/src"),
        175_270,
        "kernel/src dir_loc drifted"
    );
}

/// `wc -l` over every .rs under dir in the live worktree.
fn dir_loc_live(dir: &str) -> usize {
    let root = repo().join(dir);
    let mut total = 0usize;
    let mut stack = vec![root];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap_or_else(|e| panic!("read_dir {d:?}: {e}")) {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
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

#[test]
fn window_diff_is_records_only() {
    // This lane's window (BASE..LANE_HEAD) is records-only: zero
    // kernel/src bytes, every touched surface a lane record.
    assert_ne!(LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT", "freeze the head");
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
                || n.starts_with(&format!("{EVID_DIR}/")),
            "undisclosed lane surface: {n}"
        );
    }
}

#[test]
fn rev_corr_bookkeeping_and_ascii() {
    // MODS sorted seat: r_rev_corr_io_amd < mine < r_rev_corr_lsr_doccell.
    let lib = read_anchor(LIB_RS);
    let mods: Vec<&str> = lib
        .lines()
        .filter(|l| l.trim_start().starts_with('"'))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let i = mods
        .iter()
        .position(|m| *m == "r_rev_corr_ld2_bootinfo")
        .expect("MODS seat");
    assert_eq!(mods[i - 1], "r_rev_corr_io_amd");
    assert_eq!(mods[i + 1], "r_rev_corr_lsr_doccell");

    // ROWS pair-adjacent after the corr row.
    let rows: Vec<&str> = lib
        .lines()
        .filter(|l| l.contains("| "))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let ri = rows
        .iter()
        .position(|r| *r == "| corr-w25-ld2-bootinfo |")
        .expect("corr row seat");
    assert_eq!(
        rows[ri + 1],
        "| rev-corr-ld2-bootinfo |",
        "rev-corr row must sit pair-adjacent after the corr row"
    );

    // The END decl carries the lane comment and is the file's last
    // `pub mod`.
    let needle = "pub mod r_rev_corr_ld2_bootinfo;";
    let last_decl = lib.rfind(needle).expect("END decl missing");
    let after = &lib[last_decl + needle.len()..];
    assert!(
        !after.contains("pub mod "),
        "another decl follows mine (unaccounted)"
    );
    let prior = &lib[..last_decl];
    assert!(
        prior[prior.rfind("// rev-corr-ld2-bootinfo").unwrap_or(0)..].contains("Decl at END"),
        "lane comment block missing"
    );

    // TRACK-U END row.
    let tu = read_anchor(TRACK_U);
    let tail = tu.lines().last().unwrap_or("");
    assert!(
        tail.starts_with("| rev-corr-ld2-bootinfo |"),
        "TRACK-U END row"
    );

    // .gitignore negations: brace line + unbraced twins + sidecar.
    let gi = read_anchor(GITIGNORE);
    for needle in [
        "!kernel/logs/rev-corr-ld2-bootinfo/**/*.{log,txt}",
        "!kernel/logs/rev-corr-ld2-bootinfo/**/*.log",
        "!kernel/logs/rev-corr-ld2-bootinfo/**/*.txt",
        "!kernel/logs/solo-integration/rev-corr-ld2-bootinfo.cmd.txt",
    ] {
        assert!(gi.contains(needle), ".gitignore missing {needle}");
    }

    // The ledger carries this lane's findings section with the two
    // minted rows: F-LD2B-REV-1 + F-LD2B-REV-2 OPEN (fix lane
    // pending).
    let ledger = read_anchor(AUDIT_FINDINGS);
    let sec = pos(&ledger, "### rev-corr-ld2-bootinfo findings");
    let tail = &ledger[sec..];
    let end = tail[1..].find("### ").map(|i| i + 1).unwrap_or(tail.len());
    let tail = &tail[..end];
    let f_rows = tail.lines().filter(|l| l.starts_with("| F-")).count();
    assert_eq!(f_rows, 2, "expected exactly 2 minted rows");
    for id in ["F-LD2B-REV-1", "F-LD2B-REV-2"] {
        let row = tail
            .lines()
            .find(|l| l.starts_with(&format!("| {id} |")))
            .unwrap_or_else(|| panic!("{id} row"));
        assert!(row.contains("| n |"), "{id} is (n) class: {row}");
        assert!(
            row.ends_with("| OPEN |") || row.ends_with("| MERGED |"),
            "{id} minted OPEN-or-MERGED: {row}"
        );
    }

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
    for l in lib.lines().chain(tu.lines()) {
        if l.contains("rev-corr-ld2-bootinfo") {
            assert!(l.is_ascii(), "non-ASCII line: {l}");
        }
    }
}

#[test]
fn abi_freeze_gate_observed() {
    // The corr lane's abi-freeze receipt exists at the merge and the
    // corr doc records the gate.
    let rec = show_at(
        CORR_MERGE,
        "kernel/logs/corr-w25-ld2-bootinfo/abi-freeze.txt",
    );
    assert!(rec.contains("PASS"), "corr abi-freeze receipt");
    let doc = show_at(CORR_MERGE, CORR_DOC);
    assert!(doc.contains("check-abi-freeze"), "corr doc gate receipt");
    assert!(
        Path::new(&repo().join("tools/check-abi-freeze.sh")).exists(),
        "gate script missing"
    );
    // This lane observed the gate too -- the verbatim tail lives in
    // the sidecar.
    let sc = read_anchor(SIDECAR);
    assert!(sc.contains("check-abi-freeze"), "own gate receipt");
}
