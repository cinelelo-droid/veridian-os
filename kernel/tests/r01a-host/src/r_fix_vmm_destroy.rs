//! FIX lane -- `w25-vmm-destroy` (branched off
//! `origin/wave1/integration` tip `8c695e05a`): closes
//! F-VMM-5, the VSpace-destroy defect the static audit
//! ledger (docs/tracku/AUDIT_FINDINGS.md) assigned
//! `w25-vmm-destroy | IN-LANE`.
//!
//!  F-VMM-5 (P2, `destroy_vspace`,
//!      kernel/src/mm/vmm.rs): the destroy tombstoned FIRST
//!      (registry release + `note_vspace_destroyed`) and then
//!      walked the page tables; a mid-walk `return Err`
//!      (the huge-leaf-in-user-half bailout, or any `?`
//!      inside the walk) left a tombstoned root whose
//!      un-walked tail was unresumable -- a retried destroy
//!      refuses at the tombstone gate, so the tail LEAKED
//!      permanently (bounded by the resident set).
//!      RULING: never bail mid-walk. Pre-tombstone refusals
//!      stay `Err` (active-CPU, incarnation gates);
//!      once the tombstone commits the walk runs to
//!      completion and every unrecoverable entry (a
//!      PS-marked PML4E, a huge leaf no capability owns)
//!      counts the new `deferred_leaks` report counter
//!      instead of failing. The 1 GiB arm also gains the
//!      `cap_owns_phys` consult the 2 MiB arm already had
//!      (SharedFrame gigantic install is creatable in-tree).
//!      `Err` now names only a pre-tombstone refusal -- the
//!      contract is documented in-source where
//!      F-MEM-REV-1-5 is named.
//!
//! kernel/src grant: mm/vmm.rs destroy path only (the
//! DestroyVSpaceReport field, the three PS arms, the
//! F-MEM-REV-1-5 contract comment, the fn doc line).
//! Everything else is records/test-domain: this pin file,
//! the lane doc + sidecar + gate logs, lib.rs x3 admits,
//! the TRACK-U row, .gitignore negations, and the
//! sanctioned re-aims of sibling pins that needled the
//! pre-fix shape (g8_hugepage, r_pdpt_rev1, r_mem_rev1,
//! r_mem_audit1 -- each carries a `Re-aim (w25-vmm-destroy)`
//! tag).
//!
//! Lane doc `docs/tracku/W25_VMM_DESTROY.md`; sidecar
//! `kernel/logs/solo-integration/w25-vmm-destroy.cmd.txt`;
//! gate logs `kernel/logs/w25-vmm-destroy/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_vmm_destroy.rs";
    /// The lane's own content head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD or
    /// a merge-base. Frozen by the lane's pin-only anchor
    /// commit (PENDING_UNTIL_CONTENT_COMMIT guard below).
    const LANE_HEAD: &str = "PENDING_UNTIL_CONTENT_COMMIT";
    const BASE: &str = "8c695e05a";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_VMM_DESTROY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-vmm-destroy.cmd.txt";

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

    /// The destroy body (raw text).
    fn destroy() -> String {
        let vmm = read_anchor(VMM_RS);
        fn_body(&vmm, "pub fn destroy_vspace(").to_string()
    }

    /// `code` with `//` line comments stripped (a needle scan
    /// must not trip on prose the author wrote).
    fn code_only(code: &str) -> String {
        code.lines()
            .map(|l| l.split("//").next().unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    }

    // === (a) never bail mid-walk: no `return`/`?`/`Err(`
    //        reachable after the tombstone commits.

    /// Once the tombstone commits (`let mut report` onward) the
    /// walk cannot answer `Err`: no `return`, no `?`, no `Err(`
    /// remains in the post-tombstone region, and the function
    /// ends `Ok(report)`.  The pre-tombstone refusals
    /// (incarnation/active-CPU gates) stay `Err`.
    #[test]
    fn f_vmm_5_never_bails_mid_walk() {
        let body = destroy();
        let mark = pos(&body, "let mut report = DestroyVSpaceReport {");
        let ok_pos = pos(&body, "Ok(report)");
        let post = code_only(&body[mark..ok_pos]);
        let post_flat = flat(&post);
        assert!(
            !post_flat.contains("returnErr(") && !post_flat.contains("return"),
            "a mid-walk return survives post-tombstone"
        );
        assert!(
            !post.contains('?'),
            "a `?` propagation survives post-tombstone"
        );
        assert!(
            !post_flat.contains("Err("),
            "an Err constructor survives post-tombstone"
        );
        // The Ok tail is the function's only exit past the
        // tombstone.
        let tail = body[ok_pos..].trim();
        assert!(
            tail.starts_with("Ok(report)\n}"),
            "destroy_vspace's tail is not the bare `Ok(report)` return"
        );
        // The defect literal is gone everywhere.
        assert!(
            !body.contains("huge leaf in user half"),
            "the pre-fix bailout literal survives"
        );
    }

    // === (b) the report carries the deferred-leak counter.

    /// `DestroyVSpaceReport` gained `deferred_leaks: usize`
    /// (initialized zero), and each of the three PS arms
    /// counts it once -- PML4E-PS (malformed under 4-level
    /// paging), PDPT-PS (unowned 1 GiB), PD-PS (unowned
    /// 2 MiB).
    #[test]
    fn f_vmm_5_report_carries_deferred_leaks() {
        let vmm = read_anchor(VMM_RS);
        let report_struct = fn_body(&vmm, "pub struct DestroyVSpaceReport {");
        assert!(
            report_struct.contains("pub deferred_leaks: usize,"),
            "DestroyVSpaceReport lacks the deferred-leak counter"
        );
        let body = destroy();
        assert!(
            body.contains("deferred_leaks: 0,"),
            "the report init lacks deferred_leaks"
        );
        assert_eq!(
            body.matches("report.deferred_leaks += 1;").count(),
            3,
            "a PS arm lost its deferred-leak count (PML4/PDPT/PD)"
        );
    }

    // === (c) the tombstone gate still refuses retries.

    /// Pre-tombstone refusals are unchanged `Err` returns --
    /// `vspace incarnation required`, `vspace incarnation
    /// superseded`, `vspace already destroyed`, the active-CPU
    /// guards -- and `note_vspace_destroyed` still precedes
    /// every walk free.
    #[test]
    fn f_vmm_5_tombstone_gate_still_refuses() {
        let body = destroy();
        let mark = pos(&body, "let mut report = DestroyVSpaceReport {");
        let pre = &body[..mark];
        for needle in [
            "return Err(\"vspace incarnation required\")",
            "return Err(\"vspace incarnation superseded\")",
            "return Err(\"vspace already destroyed\")",
            "return Err(\"cannot destroy the active VSpace\")",
            "return Err(\"cannot destroy a VSpace active on a CPU\")",
        ] {
            assert!(pre.contains(needle), "pre-tombstone gate lost {needle}");
        }
        // The tombstone precedes the walk (the frees).
        let tomb = pos(&body, "note_vspace_destroyed(");
        let walk = pos(&body, "for pml4_i in 0..256usize");
        let first_free = pos(&body, "pmm.lock().free(leaf_phys, 0)");
        let root_free = pos(&body, "pmm.lock().free(root, 0)");
        assert!(
            tomb < walk && walk < first_free && first_free < root_free,
            "tombstone/walk ordering drifted"
        );
    }

    // === arm-by-arm classification.

    /// The three PS arms' shapes: the PML4E-PS arm counts
    /// deferred unconditionally (a PS-marked PML4E names no
    /// leaf); the PDPT-PS (1 GiB) and PD-PS (2 MiB) arms run
    /// the same `cap_owns_phys` consult the 4 KiB leaf arm
    /// has -- owned leaves skip (the cap owner manages the
    /// page), unowned ones count deferred.
    #[test]
    fn f_vmm_5_deferred_arms_classified() {
        let body = flat(&destroy());
        // PML4-level arm: PS check -> deferred count.
        let pml4_arm = pos(&body, "ifpdpt_entry&PTE_PS_BIT!=0{");
        let pml4_tail = &body[pml4_arm..];
        assert!(
            pos(pml4_tail, "report.deferred_leaks+=1;") < pos(pml4_tail, "letpdpt_phys"),
            "the PML4E-PS arm does not count deferred"
        );
        // PDPT-level arm: PS check -> cap consult -> deferred.
        let pdpt_arm = pos(&body, "ifpd_entry&PTE_PS_BIT!=0{");
        let pdpt_tail = &body[pdpt_arm..];
        let consult = pos(pdpt_tail, "cap_space.cap_owns_phys(leaf_phys)");
        let defer = pos(pdpt_tail, "report.deferred_leaks+=1;");
        let descend = pos(pdpt_tail, "letpd_phys");
        assert!(
            consult < defer && defer < descend,
            "the 1 GiB arm lost the cap_owns_phys consult or deferred count"
        );
        // PD-level arm: same shape.
        let pd_arm = pos(&body, "ifpt_entry&PTE_PS_BIT!=0{");
        let pd_tail = &body[pd_arm..];
        let consult = pos(pd_tail, "cap_space.cap_owns_phys(leaf_phys)");
        let defer = pos(pd_tail, "report.deferred_leaks+=1;");
        let descend = pos(pd_tail, "letpt_phys");
        assert!(
            consult < defer && defer < descend,
            "the 2 MiB arm lost the cap_owns_phys consult or deferred count"
        );
    }

    // === (d) host-behavioral drive: the post-tombstone walk
    //        block is spliced VERBATIM out of vmm.rs into a
    //        compilable harness (stub tables/PMM/cap-space)
    //        and run -- the executed text is production's own
    //        walk, so a reintroduced `Err` arm fails both the
    //        splice-time check and the drive.

    /// Compile + run the spliced walk; stdout of the drive.
    fn walk_drive() -> &'static str {
        static OUT: OnceLock<String> = OnceLock::new();
        OUT.get_or_init(|| {
            let src = read_anchor(VMM_RS);
            // Splice `let pml4` .. the root-free honored idiom --
            // the whole post-tombstone walk, verbatim.
            let start = pos(&src, "let pml4 = &*((root");
            let tail = &src[start..];
            let root_free = pos(tail, "pmm.lock().free(root, 0)");
            let after = &tail[root_free..];
            let ff = pos(after, "report.free_failures += 1;");
            let close = after[ff..].find('}').unwrap();
            let end = root_free + ff + close + 1;
            let mut walk = tail[..end].to_string();
            // The only renames: the direct-map deref shape and the
            // flags constant -- logic is byte-identical.
            for (a, b) in [
                (
                    "&*((root.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable)",
                    "table_at(root)",
                ),
                (
                    "&*((pdpt_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable)",
                    "table_at(pdpt_phys)",
                ),
                (
                    "&*((pd_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable)",
                    "table_at(pd_phys)",
                ),
                (
                    "&*((pt_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable)",
                    "table_at(pt_phys)",
                ),
                ("PageFlags::PRESENT.0", "PTE_PRESENT"),
            ] {
                assert!(
                    walk.contains(a),
                    "the walk block no longer carries `{a}` -- re-aim the splice"
                );
                walk = walk.replace(a, b);
            }
            assert!(
                !flat(&code_only(&walk)).contains("Err("),
                "the spliced walk carries an Err arm"
            );
            let dir = repo_root().join("target/fix-w25-vmm-destroy-host");
            std::fs::create_dir_all(&dir).unwrap();
            let src_path = dir.join("walk.rs");
            let bin_path = dir.join("walk");
            std::fs::write(&src_path, harness_source(&walk)).unwrap();
            let build = Command::new("rustc")
                .arg("--edition")
                .arg("2021")
                .arg("-O")
                .arg("-o")
                .arg(&bin_path)
                .arg(&src_path)
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output()
                .unwrap();
            assert!(
                build.status.success(),
                "spliced walk failed to compile: {}",
                String::from_utf8_lossy(&build.stderr)
            );
            let run = Command::new(&bin_path).output().unwrap();
            assert!(run.status.success(), "the walk drive failed");
            String::from_utf8(run.stdout).unwrap()
        })
    }

    /// The compilable harness: stub page tables reachable via
    /// a phys->ptr map (the direct-map deref's stand-in), a
    /// PMM recording frees (and refusals), a cap space
    /// recording owned leaf bases, then the spliced walk, then
    /// the scenario drive.
    fn harness_source(walk: &str) -> String {
        let mut s = String::from(
            r#"use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

#[derive(Clone, Copy)]
struct PhysAddr(u64);
impl PhysAddr {
    fn new(v: u64) -> Self {
        PhysAddr(v)
    }
    fn as_u64(&self) -> u64 {
        self.0
    }
}
struct PageTable {
    entries: [u64; 512],
}
const PTE_PRESENT: u64 = 1;
const PTE_PS_BIT: u64 = 1 << 7;
const PTE_ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;
const TELEMETRY_USER_VA: u64 = 1 << 30;

#[derive(Default)]
struct DestroyVSpaceReport {
    leaf_frames: usize,
    table_frames: usize,
    free_failures: usize,
    deferred_leaks: usize,
}

static TABLES: Mutex<BTreeMap<u64, usize>> = Mutex::new(BTreeMap::new());
static FREED: Mutex<Vec<u64>> = Mutex::new(Vec::new());
static FREE_FAIL: Mutex<BTreeSet<u64>> = Mutex::new(BTreeSet::new());
static CAP_OWNED: Mutex<BTreeSet<u64>> = Mutex::new(BTreeSet::new());

fn table_at(p: PhysAddr) -> &'static PageTable {
    let addr = *TABLES
        .lock()
        .unwrap()
        .get(&p.as_u64())
        .expect("unmapped table page");
    unsafe { &*(addr as *const PageTable) }
}
struct CapSpace;
impl CapSpace {
    fn cap_owns_phys(&self, p: PhysAddr) -> bool {
        CAP_OWNED.lock().unwrap().contains(&p.as_u64())
    }
}
struct PmmGuard;
impl PmmGuard {
    fn free(&self, p: PhysAddr, _order: u8) -> Result<(), ()> {
        if FREE_FAIL.lock().unwrap().contains(&p.as_u64()) {
            return Err(());
        }
        FREED.lock().unwrap().push(p.as_u64());
        Ok(())
    }
}
struct Pmm;
impl Pmm {
    fn lock(&self) -> PmmGuard {
        PmmGuard
    }
}
static PMM: Pmm = Pmm;

fn install_table(phys: u64) {
    let t: &'static mut PageTable = Box::leak(Box::new(PageTable { entries: [0; 512] }));
    TABLES.lock().unwrap().insert(phys, t as *mut PageTable as usize);
}
fn set_entry(table_phys: u64, idx: usize, entry: u64) {
    let addr = *TABLES.lock().unwrap().get(&table_phys).unwrap();
    unsafe { (*(addr as *mut PageTable)).entries[idx] = entry };
}
fn reset() {
    TABLES.lock().unwrap().clear();
    FREED.lock().unwrap().clear();
    FREE_FAIL.lock().unwrap().clear();
    CAP_OWNED.lock().unwrap().clear();
}

fn run_walk(root: PhysAddr, cap_space: &CapSpace) -> DestroyVSpaceReport {
    let mut report = DestroyVSpaceReport {
        leaf_frames: 0,
        table_frames: 0,
        free_failures: 0,
        deferred_leaks: 0,
    };
"#,
        );
        s.push_str(walk);
        s.push_str(
            r#"
    report
}

fn main() {
    // Scenario A -- clean walk: 4 KiB leaves free to the PMM,
    // a cap-owned leaf and the telemetry leaf are skipped, a
    // PMM refusal counts free_failures, tables and the root
    // count table_frames.
    reset();
    install_table(0x90000);
    install_table(0x1000);
    install_table(0x2000);
    install_table(0x3000);
    install_table(0x5000);
    install_table(0x6000);
    set_entry(0x90000, 0, 0x1000 | PTE_PRESENT); // PML4[0] -> PDPT
    set_entry(0x1000, 0, 0x2000 | PTE_PRESENT); // PDPT[0] -> PD
    set_entry(0x2000, 0, 0x3000 | PTE_PRESENT); // PD[0] -> PT
    set_entry(0x3000, 0, 0x40000 | PTE_PRESENT); // PT[0] leaf
    set_entry(0x3000, 1, 0x41000 | PTE_PRESENT); // PT[1] cap-owned leaf
    set_entry(0x1000, 1, 0x5000 | PTE_PRESENT); // PDPT[1] -> PD2
    set_entry(0x5000, 0, 0x6000 | PTE_PRESENT); // PD2[0] -> PT2
    set_entry(0x6000, 0, 0x42000 | PTE_PRESENT); // PT2[0] telemetry leaf
    set_entry(0x6000, 1, 0x70000 | PTE_PRESENT); // PT2[1] leaf
    set_entry(0x6000, 2, 0x71000 | PTE_PRESENT); // PT2[2] PMM refuses
    CAP_OWNED.lock().unwrap().insert(0x41000);
    FREE_FAIL.lock().unwrap().insert(0x71000);
    let r = run_walk(PhysAddr::new(0x90000), &CapSpace);
    println!(
        "A leaf={} table={} fail={} defer={}",
        r.leaf_frames, r.table_frames, r.free_failures, r.deferred_leaks
    );
    // leaf 0x40000 + 0x70000 free (2); 0x41000 cap-owned and
    // 0x42000 telemetry skip; 0x71000 refuses (fail=1);
    // PT, PT2, PD, PD2, PDPT, PML4 = 6 table frames.
    assert_eq!(r.leaf_frames, 2);
    assert_eq!(r.table_frames, 6);
    assert_eq!(r.free_failures, 1);
    assert_eq!(r.deferred_leaks, 0);

    // Scenario B -- unrecoverable entries at all three PS
    // levels count deferred and the walk completes.
    reset();
    install_table(0xA0000);
    install_table(0x11000);
    install_table(0x12000);
    install_table(0x13000);
    set_entry(0xA0000, 0, 0x11000 | PTE_PRESENT); // PML4[0] -> PDPT
    set_entry(0xA0000, 5, 0x99000 | PTE_PRESENT | PTE_PS_BIT); // malformed PML4E
    set_entry(0x11000, 0, 0x80000 | PTE_PRESENT | PTE_PS_BIT); // unowned 1 GiB leaf
    set_entry(0x11000, 1, 0x12000 | PTE_PRESENT); // PDPT[1] -> PD
    set_entry(0x12000, 0, 0x200000 | PTE_PRESENT | PTE_PS_BIT); // unowned 2 MiB leaf
    set_entry(0x12000, 1, 0x13000 | PTE_PRESENT); // PD[1] -> PT
    set_entry(0x13000, 0, 0x43000 | PTE_PRESENT); // PT[0] leaf
    let r = run_walk(PhysAddr::new(0xA0000), &CapSpace);
    println!(
        "B leaf={} table={} fail={} defer={}",
        r.leaf_frames, r.table_frames, r.free_failures, r.deferred_leaks
    );
    // One defer per PS level; the walk still freed the leaf,
    // the three tables and the root -- it ran to completion.
    assert_eq!(r.deferred_leaks, 3);
    assert_eq!(r.leaf_frames, 1);
    assert_eq!(r.table_frames, 4);
    assert_eq!(r.free_failures, 0);
    // The unrecoverable leaves were never freed.
    let freed = FREED.lock().unwrap();
    assert!(!freed.contains(&0x80000) && !freed.contains(&0x200000));
    drop(freed);

    // Scenario C -- the same huge leaves WITH capability
    // ownership skip cleanly: no deferred, no free.
    reset();
    install_table(0xB0000);
    install_table(0x21000);
    install_table(0x22000);
    install_table(0x23000);
    set_entry(0xB0000, 0, 0x21000 | PTE_PRESENT);
    set_entry(0x21000, 0, 0x80000 | PTE_PRESENT | PTE_PS_BIT); // owned 1 GiB leaf
    set_entry(0x21000, 1, 0x22000 | PTE_PRESENT);
    set_entry(0x22000, 0, 0x200000 | PTE_PRESENT | PTE_PS_BIT); // owned 2 MiB leaf
    set_entry(0x22000, 1, 0x23000 | PTE_PRESENT);
    set_entry(0x23000, 0, 0x44000 | PTE_PRESENT);
    CAP_OWNED.lock().unwrap().insert(0x80000);
    CAP_OWNED.lock().unwrap().insert(0x200000);
    let r = run_walk(PhysAddr::new(0xB0000), &CapSpace);
    println!(
        "C leaf={} table={} fail={} defer={}",
        r.leaf_frames, r.table_frames, r.free_failures, r.deferred_leaks
    );
    assert_eq!(r.deferred_leaks, 0);
    assert_eq!(r.leaf_frames, 1);
    let freed = FREED.lock().unwrap();
    assert!(!freed.contains(&0x80000) && !freed.contains(&0x200000));
    drop(freed);
}
"#,
        );
        s
    }

    /// The compiled walk: a clean tree frees leaves + tables
    /// (A), unrecoverable entries at all three PS levels count
    /// deferred while the walk completes (B), cap-owned huge
    /// leaves skip without deferred (C) -- the drive is
    /// production's own post-tombstone text, so a regressed
    /// `Err` arm breaks the splice contract outright.
    #[test]
    fn f_vmm_5_walk_host_drive() {
        let out = walk_drive();
        for line in [
            "A leaf=2 table=6 fail=1 defer=0",
            "B leaf=1 table=4 fail=0 defer=3",
            "C leaf=1 table=4 fail=0 defer=0",
        ] {
            assert!(out.contains(line), "walk drive missing `{line}`:\n{out}");
        }
    }

    // === scope + bookkeeping.

    /// The dispatch's grant covers exactly the destroy path:
    /// kernel/src/mm/vmm.rs.  No other kernel/src, shared,
    /// libveridian or init/src byte differs, and every
    /// authored file sits on a declared surface (the four
    /// sibling pins carry sanctioned re-aims only).
    #[test]
    fn fix_scope_kernel_src_limited_to_vmm() {
        let names = diff_names(BASE, &["kernel/src", "shared", "libveridian", "init/src"]);
        assert_eq!(
            names,
            vec!["kernel/src/mm/vmm.rs".to_string()],
            "kernel-src bytes touched outside the vmm.rs grant: {names:?}"
        );
        let declared = [
            VMM_RS,
            TRACKER,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
            "docs/tracku/AUDIT_FINDINGS.md",
            "kernel/tests/r01a-host/src/g8_hugepage.rs",
            "kernel/tests/r01a-host/src/r_pdpt_rev1.rs",
            "kernel/tests/r01a-host/src/r_mem_rev1.rs",
            "kernel/tests/r01a-host/src/r_mem_audit1.rs",
        ];
        for f in diff_names(BASE, &["."]) {
            if f.starts_with("kernel/logs/w25-vmm-destroy/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    /// The lane's own bookkeeping: TRACK-U END row, lib.rs x3
    /// admits (sorted MODS + pair-adjacent ROWS + END decl),
    /// lane doc + sidecar authored, .gitignore negations,
    /// US-ASCII on authored surfaces.
    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-vmm-destroy |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "w25-vmm-destroy");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_vmm_destroy;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_vmm_destroy;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_vmm_destroy\""), "MODS admit");
        assert!(lib.contains("\"| w25-vmm-destroy |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_w25_irq_kick_wedge" <
        // "r_fix_vmm_destroy" < "r_fp1".
        let mine = line_idx(&lib, "\"r_fix_vmm_destroy\"");
        let prev = line_idx(&lib, "\"r_fix_w25_irq_kick_wedge\"");
        let next = line_idx(&lib, "\"r_fp1\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| w25-vmm-atomicity |" <
        // "| w25-vmm-destroy |" < "| w25-xattr |".
        let my_row = line_idx(&lib, "\"| w25-vmm-destroy |\"");
        let prev_row = line_idx(&lib, "\"| w25-vmm-atomicity |\"");
        let next_row = line_idx(&lib, "\"| w25-xattr |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in [
            "F-VMM-5",
            "destroy_vspace",
            "deferred_leaks",
            "w25-vmm-destroy",
        ] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_vmm_destroy") || l.contains("w25-vmm-destroy"))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
        let ignore = std::fs::read_to_string(repo_root().join(".gitignore")).unwrap();
        for needle in [
            "!kernel/logs/w25-vmm-destroy/**/*.log",
            "!kernel/logs/w25-vmm-destroy/**/*.txt",
            "!kernel/logs/solo-integration/w25-vmm-destroy.cmd.txt",
        ] {
            assert!(ignore.contains(needle), ".gitignore missing {needle}");
        }
    }
}
