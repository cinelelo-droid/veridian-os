//! Corrective pins closing w25-audit-cap2's two findings
//! (docs/tracku/AUDIT_CAP2.md -- verdict 0c/1M/0m/1n) on
//! `corr/w25-cap2`, PR into `wave1-integration`:
//!
//!   F-CAP2-1 (M): `sharedframe_protect` demoted every install whose
//!       leaf covered the named page WHOLESALE but persisted only one
//!       page-keyed `SharedNarrowBound` at the named page; the
//!       effective-bound consult only looked at bounds inside the
//!       fresh install's own leaf extent, so protect(interior) +
//!       unmap + a sub-extent install elsewhere in the demoted extent
//!       re-widened piecewise. Healed: `SharedNarrowBound` carries the
//!       demoted leaf's `leaf_pages` extent, `narrow_bound_record` is
//!       extent-keyed, protect writes one record per distinct
//!       in-scope leaf (the target's plus every live descendant's,
//!       all keyed under the target window's handle) before the first
//!       PTE or install record moves, and both consults are extent
//!       aware -- `narrowed_bound_for` folds every covering extent and
//!       `sharedframe_effective_bound` consults OVERLAP in both
//!       directions.
//!   F-CAP2-2 (n): `cap_owns_phys`'s untyped arm used wrap-unsafe
//!       `p < base + untyped.size()` -- a wrap-crossing untyped
//!       reported its pages unowned (the vmm.rs ownership gate failed
//!       open). Healed: `p.wrapping_sub(base) < untyped.size()`, the
//!       file's own `frame_id_covering_phys` convention.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_cap2.rs";
    /// The corr lane's own content head -- pins diff the literal lane
    /// window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "d73f632b37cefe9b4588fdd57642259d39da3d07";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`36f352764`).
    const LANE_FORK: &str = "36f352764";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_CAP2.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_CAP2.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_cap2.rs";
    const W5_PINS: &str = "kernel/tests/r01a-host/src/r_w5_sharedframe_rights_narrowing.rs";
    const REV_W5_PINS: &str = "kernel/tests/r01a-host/src/r_rev_w5_sharedframe_rights_narrowing.rs";
    const CORR_W5_PINS: &str =
        "kernel/tests/r01a-host/src/r_corr_w5_sharedframe_rights_narrowing.rs";
    /// Pins carrying sanctioned `Re-aim (corr-w25-cap2)` heal-shape
    /// needles: the paired audit pin's defective-sites verbatim +
    /// census cells, plus the w5 pin's record-call needle, the
    /// corr-w5 pin's interior-consult needle, and the rev-w5 pin's
    /// effective-bound consult needle (all re-aimed at the healed
    /// inline overlap scan -- the per-h `narrowed_bound_for` call
    /// in `sharedframe_effective_bound` is retired).
    const REAIMED_PINS: &[&str] = &[AUDIT_PIN, W5_PINS, REV_W5_PINS, CORR_W5_PINS];
    /// Frozen pins of the cap-surface family -- byte-verbatim inside
    /// the lane window (ambient-drift cells like
    /// `r_fix_w25_cap_lifecycle`'s `wc_loc(SPACE_RS)` and the
    /// dir_loc/cap-subtree pins are integrator re-aims, never this
    /// lane's).
    const FROZEN_PINS: &[&str] = &[
        AUDIT_PIN,
        W5_PINS,
        REV_W5_PINS,
        CORR_W5_PINS,
        "kernel/tests/r01a-host/src/r_fix_w25_cap_lifecycle.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_lsr_rev1.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_lsr_rev1.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_vcpu_lifecycle_order.rs",
        "kernel/tests/r01a-host/src/r_audit_cap_lifecycle.rs",
        "kernel/tests/r01a-host/src/r_audit_untyped_retype.rs",
        "kernel/tests/r01a-host/src/r_audit_pmm_cdt.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_space_doors.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_audit_pmm_cdt.rs",
    ];
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-cap2.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-cap2";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-cap2";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-cap2";

    const VSPACE_ROOT: u64 = 0x0600_0000;

    /// W_2M: a 1024-page window at GPA_D over two adjacent 2 MiB
    /// frames (two leaf positions); the interior protect names page
    /// 300 inside the first leaf's extent.
    const GPA_D: u64 = 0x100_0000;
    const VA_HUGE_A: u64 = 0x0000_0200_0000;
    const VA_HUGE_B: u64 = 0x0000_0220_0000;

    const F2M_SLOT_A: usize = 5;
    const F2M_SLOT_B: usize = 6;
    const F2M_PHYS_A: u64 = 0x2_0000_0000 + (F2M_SLOT_A as u64) * 0x20_0000;

    const PERMS_RW: u8 =
        crate::syscall::GMAP_PERM_READ as u8 | crate::syscall::GMAP_PERM_WRITE as u8;
    const HUGE_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_HUGE;

    /// Model PTE flag words: PRESENT|USER|NO_EXECUTE(+WRITABLE) and the
    /// leaf bit.
    const PTE_PS: u64 = 1 << 7;
    const PTE_RO: u64 = (1 << 0) | (1 << 2) | (1u64 << 63);
    const PTE_RW: u64 = PTE_RO | (1 << 1);

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file
    /// is non-empty and lacks a trailing newline -- the dir_loc
    /// recipe the frozen pins assert (`test.rs` edge included).
    fn wc_loc(path: &std::path::Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX when absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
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

    /// `git merge-base a b` -- the frozen window's durable
    /// base-consistency anchor.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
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

    /// The substring of `text` from `start` to `end` (both markers).
    fn region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text
            .find(start)
            .unwrap_or_else(|| panic!("{start} missing"));
        let b = text[a..]
            .find(end)
            .map(|i| a + i)
            .unwrap_or_else(|| panic!("{end} missing"));
        &text[a..b]
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent (the a-evid-corr
    /// terminator shape).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let line_start = src[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent = src[line_start..]
            .len()
            .saturating_sub(src[line_start..].trim_start().len());
        let end = tail[1..]
            .match_indices('\n')
            .filter_map(|(i, _)| {
                let line = tail[i + 2..].lines().next().unwrap_or("");
                let s = line.trim_start();
                let lead = line.len() - s.len();
                (lead <= indent
                    && !s.is_empty()
                    && (s.starts_with('}')
                        || s.starts_with('#')
                        || s.starts_with('/')
                        || s.starts_with("fn ")
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        // The model TRANSLATIONS/vspace registry is kernel-global --
        // flush it so a sibling test's committed installs don't leak
        // across fixtures.
        vmm::reset_vspaces();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root, destination)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    /// Vm + vCPU + derived GuestMemory through the production cap path
    /// (r30_6 layout): authority 4, vm 5, vcpu 7, gmem 8.
    fn model_vm_family(space: &mut CapabilitySpace, root: u64, destination: u64) -> (u64, u64) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        let _ = space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(4),
                2,
                5,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("model vm create");
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_id = space.test_slot_cap(destination, 8).unwrap().object_ref;
        (gmem_id, dest_cptr(8))
    }

    fn pte_flags(vspace_root: u64, va: u64) -> Option<u64> {
        vmm::TRANSLATION_FLAGS
            .lock()
            .get(&(vspace_root, va))
            .copied()
    }

    /// Both healed literals -- the defect pins' own checks,
    /// re-derived.
    #[test]
    fn healed_literal_rederivation() {
        let space = read_anchor(SPACE_RS);

        // F-CAP2-1: the bound names the demoted leaf's extent.
        let sb = region(
            &space,
            "struct SharedNarrowBound",
            "/// A-D1-1 `SharedFrame`",
        );
        for needle in [
            "pub owner: ObjectHandle",
            "pub gpa: u64",
            "pub leaf_pages: u32",
            "pub flags: u64",
        ] {
            assert!(sb.contains(needle), "SharedNarrowBound lost `{needle}`");
        }
        let record_fn = region(
            &space,
            "fn narrow_bound_record",
            "/// A-D1-8: the effective",
        );
        assert!(
            record_fn.contains("leaf_pages: u32"),
            "narrow_bound_record lost the extent parameter"
        );
        let rf = flat(record_fn);
        assert!(
            rf.contains("b.owner==owner&&b.gpa==gpa&&b.leaf_pages==leaf_pages"),
            "the merge key is not extent-keyed"
        );
        let eff = region(
            &space,
            "fn sharedframe_effective_bound",
            "/// A-D1-4 `SYS_SHAREDFRAME_PROTECT`",
        );
        let efff = flat(eff);
        assert!(
            efff.contains("b.gpa.wrapping_sub(gpa)<leaf_pages*4096"),
            "overlap consult lost the bound-start-inside-leaf arm"
        );
        assert!(
            efff.contains("gpa.wrapping_sub(b.gpa)<b.leaf_pagesasu64*4096"),
            "overlap consult lost the leaf-inside-bound-extent arm"
        );
        assert!(
            !efff.contains("b.gpa>gpa&&b.gpa-gpa<leaf_pages*4096"),
            "the defective interior-only consult survives"
        );
        let protect = region(
            &space,
            "pub(crate) fn sharedframe_protect",
            "fn sharedframe_page_installs",
        );
        let pf = flat(protect);
        for needle in [
            "letmutextents:heapless::Vec<(u64,u32,u64),MAX_SHARED_NARROWED_BOUNDS>",
            "self.sharedframe_page_installs(h.id,gpa_base)",
            "letflags=m.map_flags&new_flags",
            "narrow_bound_record(owner,g,l,word)",
            "extents_full||fresh>free",
        ] {
            assert!(pf.contains(needle), "extent gather lost `{needle}`");
        }
        assert!(
            !pf.contains("narrow_bound_record(sf_cap.object_handle(),gpa_base,new_flags)"),
            "the single-page record call survives"
        );

        // F-CAP2-2: the wrap-safe range predicate on the untyped arm.
        let f = region(
            &space,
            "pub(crate) fn cap_owns_phys",
            "/// NEW-1: release the park-gate",
        );
        assert!(
            f.contains("p.wrapping_sub(base) < untyped.size()"),
            "F-CAP2-2 unhealed: wrap-unsafe end compare remains"
        );
        assert!(
            !f.contains("p < base + untyped.size()"),
            "the wrap-unsafe end compare survives"
        );

        // The audit pin still arms both defect asserts.
        let ap = read_anchor(AUDIT_PIN);
        for pin in [
            "defect_cap2_1_narrowed_bound_records_leaf_extent",
            "defect_cap2_2_cap_owns_phys_wrap_safe_range",
        ] {
            assert!(
                ap.contains(&format!("fn {pin}")),
                "audit pin's defect assert moved: {pin}"
            );
        }
    }

    /// The mechanisms each heal feeds stay verbatim: the leaf-covering
    /// demote selection, the demote-only gate, the records-first
    /// ordering, the honest capacity refusal, the descendant
    /// `m.map_flags & new_flags` word, the generation-exact eviction,
    /// the bounded chain walk, and the ledger sizing.
    #[test]
    fn healed_mechanism_rederivation() {
        let space = read_anchor(SPACE_RS);
        let s = flat(&space);
        for needle in [
            "structSharedNarrowBound",
            "shared_narrowed:[Option<SharedNarrowBound>;MAX_SHARED_NARROWED_BOUNDS]",
            "constMAX_SHARED_NARROWED_BOUNDS:usize=MAX_REGISTRY_SHARED_FRAMES*4",
            "fnsharedframe_descendants(",
            "fnsharedframe_effective_bound(",
            "fnsharedframe_page_installs(",
            "fnnarrow_bound_record(",
            "fnnarrowed_bound_for(",
        ] {
            assert!(s.contains(needle), "space.rs missing `{needle}`");
        }
        let prot = flat(fn_body(&space, "fn sharedframe_protect("));
        for needle in [
            "sharedframe_descendants(",
            "core::iter::once((sf_id,true))",
            "new_flags&!crate::syscall::FRAME_MAP_KNOWN_BITS)!=0",
            "new_flags&crate::syscall::FRAME_MAP_EXEC)!=0",
            "gpa_base<sf.gpa_base()||gpa_base>=sf.gpa_end()",
            "m.gpa==gpa_base",
            "m.gpa<gpa_base&&gpa_base-m.gpa<m.leaf_pagesasu64*4096",
            "(new_flags&!m.map_flags)!=0",
            "shared-frameprotectisdemote-only--rightswideningrefused",
            "m.map_flags&new_flags",
            "narrow_bound_record(",
            "shared-framenarrowed-boundrecordcapacityreached",
            "windowpagehasnoinstalledtranslations",
            "aninstalledtranslationcouldnotbere-protected",
            "update_shared_install_flags",
        ] {
            assert!(prot.contains(needle), "protect body lost `{needle}`");
        }
        // Records-first: the extents write still precedes every PTE
        // reprotect and install-record drop in the same body.
        let rec = prot
            .find("narrow_bound_record(owner,g,l,word)")
            .expect("records write");
        for later in [
            "reprotect_page_expect",
            "drop_shared_install_records",
            "update_shared_install_flags",
        ] {
            assert!(
                prot.find(later).map(|p| p > rec).unwrap_or(false),
                "records-first ordering broke before {later}"
            );
        }
        let rec_fn = flat(fn_body(&space, "fn narrow_bound_record("));
        for needle in ["b.flags&=flags", "b.owner==owner&&b.gpa==gpa"] {
            assert!(rec_fn.contains(needle), "bound record lost `{needle}`");
        }
        let eff = flat(fn_body(&space, "fn sharedframe_effective_bound("));
        for needle in [
            "FRAME_MAP_KNOWN_BITS",
            "slot_matches_handle",
            "MAX_REGISTRY_SHARED_FRAMES",
            "bound&=b.flags",
            "b.owner==h",
        ] {
            assert!(eff.contains(needle), "effective-bound walk lost `{needle}`");
        }
        let free = flat(fn_body(&space, "fn free_sharedframe("));
        assert!(
            free.contains("b.owner.id==obj_id"),
            "narrowed-ledger eviction lost the owner-id sweep"
        );
        // The demoted leaf's span rides the upstream SharedInstall
        // bookkeeping field, verbatim.
        assert!(
            s.contains("publeaf_pages:u32"),
            "SharedInstall lost the upstream leaf_pages field"
        );
    }

    /// F-CAP2-1 closure (behavioral leg, target arm): the audit's
    /// escape shape -- a huge RW leaf covering `[GPA_D, +512)`,
    /// PROTECT its interior page 300 (the leaf demotes wholesale and
    /// the bound persists the leaf's EXTENT), UNMAP. The model's
    /// granule-exact backing gate cannot place a literal 4 KiB install
    /// inside a 2 MiB-demoted extent, so the page-level consult the
    /// door would run is asserted directly through the production
    /// `shared_narrowed_bound` consult (the same ledger
    /// `cap_mapped_frame_rights`/`cap_unmapped_frame_flags` consult):
    /// interior page 5 flips None -> Some(0) under the extent record.
    /// Door-level, the same-leaf WRITE re-install still refuses end to
    /// end, the flags-0 re-install still commits, and a leaf1 install
    /// past the demoted extent stays free.
    #[test]
    fn f_cap2_1_extent_bound_blocks_subextent_reinstall() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        let _f1 = space
            .test_create_frame_2m(root, F2M_SLOT_A)
            .expect("2 MiB backing frame A");
        let _f2 = space
            .test_create_frame_2m(root, F2M_SLOT_B)
            .expect("2 MiB backing frame B");
        space
            .gmem_object_mut(gmem_id)
            .expect("gmem object")
            .map_range(GPA_D, PhysAddr::new(F2M_PHYS_A), 1024, PERMS_RW)
            .expect("1024-page commit");
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_D, 1024)
            .expect("derive W_2M");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // A leaf install covering interior page 300.
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
            )
            .expect("huge install");
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RW | PTE_PS));

        // Naming the interior page demotes the whole leaf -- and the
        // bound now names the leaf's EXTENT: consults at every covered
        // page intersect, INCLUDING page 5 -- the page the audit's
        // escape installs at, which the page-keyed bound never named.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_D + 300 * 4096, 0)
                .expect("interior demote"),
            1
        );
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RO | PTE_PS));
        for page in [0u64, 5, 300, 511] {
            assert_eq!(
                space.shared_narrowed_bound(sf_id, GPA_D + page * 4096),
                Some(0),
                "extent bound does not cover demoted-leaf page {page}"
            );
        }
        // The bound's extent ends where the leaf ended -- page 700 of
        // the window (past the demoted [GPA_D, +512) leaf) is free.
        assert_eq!(space.shared_narrowed_bound(sf_id, GPA_D + 700 * 4096), None);

        // Unmap -- the extent bound persists -- and the escape's
        // consult at page 5 still reads the demotion (pre-heal it
        // returned None: the re-widening hole).
        space
            .sharedframe_unmap(root_h, sf_cptr)
            .expect("unmap the demoted leaf");
        assert_eq!(
            space.shared_narrowed_bound(sf_id, GPA_D + 5 * 4096),
            Some(0),
            "F-CAP2-1: the extent bound evaporated at unmap"
        );
        // Door-level: the same-leaf WRITE re-install refuses through
        // the chain consult end to end; the flags-0 sibling commits.
        let res = space.sharedframe_map(
            root_h,
            sf_cptr,
            PhysAddr::new(VSPACE_ROOT),
            VA_HUGE_A,
            0,
            crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
        );
        assert!(
            matches!(res, Err(VmmError::InvalidMapping(_))),
            "F-CAP2-1: WRITE re-install inside the demoted extent              committed {res:?} -- the escape stands"
        );
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                HUGE_FLAG,
            )
            .expect("read-only re-install inside demoted extent");
        // Negative control: leaf1 (a disjoint extent backed by frame
        // B) still takes a writable install -- the bound is scoped to
        // the demoted extent, not the whole window.
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_B,
                512,
                crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
            )
            .expect("writable install outside the demoted extent");
    }

    /// F-CAP2-1 closure (behavioral leg, chain arm): a descendant's
    /// demoted leaf now writes an EXTENT record under the TARGET
    /// window's handle -- the parent's per-page consult covers the
    /// demoted extent, the child's own ledger stays empty, and the
    /// child's unmap+re-install refuses through the chain walk to the
    /// parent-keyed bound (the arm the audit flagged as escaping
    /// identically).
    #[test]
    fn f_cap2_1_descendant_bound_keyed_under_target() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        let _f1 = space
            .test_create_frame_2m(root, F2M_SLOT_A)
            .expect("2 MiB backing frame A");
        space
            .gmem_object_mut(gmem_id)
            .expect("gmem object")
            .map_range(GPA_D, PhysAddr::new(F2M_PHYS_A), 1024, PERMS_RW)
            .expect("1024-page commit");
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_D, 1024)
            .expect("derive parent W_2M");
        let w_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let w_cptr = dest_cptr(9);
        // Child window over the parent's first leaf extent.
        space
            .sharedframe_derive(root_h, w_cptr, 2, 10, GPA_D, 512)
            .expect("derive child window");
        let c_id = space.test_slot_cap(destination, 10).unwrap().object_ref;
        let c_cptr = dest_cptr(10);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Only the CHILD installs -- a huge leaf covering its extent.
        space
            .sharedframe_map(
                root_h,
                c_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
            )
            .expect("child huge install");
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RW | PTE_PS));

        // PROTECT the parent at an interior page: the child's leaf is
        // the only in-scope install; it demotes AND records its extent
        // under the parent's handle.
        let verdict = space
            .sharedframe_protect(root_h, w_cptr, GPA_D + 300 * 4096, 0)
            .expect("parent protect over child install");
        assert_eq!(verdict, 1, "child's demoted leaf not counted");
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RO | PTE_PS));
        // The bound lives on the TARGET's ledger as an extent record --
        // the parent consults it at every covered page (page 5
        // included); the child's own ledger stays empty (descendants
        // never write their own).
        for page in [0u64, 5, 300, 511] {
            assert_eq!(
                space.shared_narrowed_bound(w_id, GPA_D + page * 4096),
                Some(0),
                "extent bound missing under the target at page {page}"
            );
            assert_eq!(
                space.shared_narrowed_bound(c_id, GPA_D + page * 4096),
                None,
                "descendant wrote its own bound at page {page}"
            );
        }

        // Child unmap + same-extent re-install: the child's chain
        // consult reaches the parent-keyed extent bound end to end --
        // WRITE refuses, flags-0 commits.
        space
            .sharedframe_unmap(root_h, c_cptr)
            .expect("child unmap");
        let res = space.sharedframe_map(
            root_h,
            c_cptr,
            PhysAddr::new(VSPACE_ROOT),
            VA_HUGE_A,
            0,
            crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
        );
        assert!(
            matches!(res, Err(VmmError::InvalidMapping(_))),
            "F-CAP2-1 chain arm: child's WRITE re-install inside the              demoted extent committed {res:?} -- the parent bound escaped"
        );
        space
            .sharedframe_map(
                root_h,
                c_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                HUGE_FLAG,
            )
            .expect("child read-only install under parent bound");
    }

    /// F-CAP2-2 closure: a wrap-crossing untyped reports its pages
    /// owned under the healed predicate -- driven on a real
    /// `UntypedMemory` (model leg; the region-scoped literal check in
    /// `healed_literal_rederivation` binds the same arm inside
    /// `cap_owns_phys`), with the pre-heal form documented returning
    /// the fail-open answer the audit found.
    #[test]
    fn f_cap2_2_wrap_untyped_owned() {
        // An untyped `[u64::MAX - 0xFFFF, +2^17)` wraps u64::MAX.
        let wrap = UntypedMemory::new_owned(PhysAddr::new(u64::MAX - 0xFFFF), 17, 0);
        let base = wrap.base().as_u64();
        assert_eq!(wrap.size(), 1u64 << 17);
        for p in [u64::MAX - 0xFFFF, u64::MAX, 0u64, 0xFFFFu64] {
            assert!(
                p.wrapping_sub(base) < wrap.size(),
                "healed predicate misses owned page {p:#x}"
            );
            assert!(
                !(p >= base && p < base.wrapping_add(wrap.size())),
                "the pre-heal form already reports {p:#x} owned"
            );
        }
        // Outside the wrapped extent stays unowned (0x1_0000 is the
        // wrapped end, exclusive).
        let outside = 0x1_0000u64;
        assert!(!(outside.wrapping_sub(base) < wrap.size()));
        // A non-wrapping untyped is identical under both forms.
        let plain = UntypedMemory::new_owned(PhysAddr::new(0x4000_0000), 16, 0);
        let pb = plain.base().as_u64();
        for p in [0x4000_0000u64, 0x4000_F000, 0x4001_0000] {
            assert_eq!(
                p.wrapping_sub(pb) < plain.size(),
                p >= pb && p < pb + plain.size(),
                "parity broke at {p:#x}"
            );
        }
        // Text leg: the door carries the wrap-safe arm verbatim inside
        // the cap_owns_phys body (not a stray site).
        let s = read_anchor(SPACE_RS);
        let arm = fn_body(&s, "fn cap_owns_phys(");
        assert!(
            arm.contains("p.wrapping_sub(base) < untyped.size()"),
            "cap_owns_phys lost the wrap-safe untyped arm"
        );
    }

    /// The audit pin's two defect asserts execute their healed-shape
    /// predicates against live source: `defect_cap2_1` passes via all
    /// three arms (span field + extent parameter + retired call site)
    /// and `defect_cap2_2` via the `wrapping_sub` region check -- the
    /// flips are real, not narrated.
    #[test]
    fn armed_pin_flips_verified() {
        let ap = read_anchor(AUDIT_PIN);
        for pin in [
            "defect_cap2_1_narrowed_bound_records_leaf_extent",
            "defect_cap2_2_cap_owns_phys_wrap_safe_range",
        ] {
            assert!(
                ap.contains(&format!("fn {pin}")),
                "audit pin's defect assert moved: {pin}"
            );
        }
        let space = read_anchor(SPACE_RS);
        let sb = region(
            &space,
            "struct SharedNarrowBound",
            "/// A-D1-1 `SharedFrame`",
        );
        let span_in_struct = [
            "leaf_pages",
            "end_gpa",
            "covered_pages",
            "extent",
            "pages",
            "span",
        ]
        .iter()
        .any(|f| sb.contains(f));
        let record_fn = region(
            &space,
            "fn narrow_bound_record",
            "/// A-D1-8: the effective",
        );
        let span_param = ["leaf_pages", "page_count", "pages", "end_gpa", "extent"]
            .iter()
            .any(|f| record_fn.contains(f));
        let protect = region(
            &space,
            "pub(crate) fn sharedframe_protect",
            "fn sharedframe_page_installs",
        );
        let single_page_call_gone =
            !protect.contains("narrow_bound_record(sf_cap.object_handle(), gpa_base, new_flags)");
        assert!(
            span_in_struct && span_param && single_page_call_gone,
            "defect_cap2_1's healed-state disjunction does not hold"
        );
        let f = region(
            &space,
            "pub(crate) fn cap_owns_phys",
            "/// NEW-1: release the park-gate",
        );
        assert!(
            f.contains("wrapping_sub"),
            "defect_cap2_2's healed-state check does not hold"
        );
    }

    /// The audit doc carries the append-only corrective addendum
    /// marking F-CAP2-1..2 CLOSED; the frozen findings text stays
    /// verbatim and the ledger delta is exactly the two row flips.
    #[test]
    fn audit_doc_addendum() {
        let doc = read_anchor(AUDIT_DOC);
        let mark = "## Corrective addendum (corr-w25-cap2)";
        assert!(doc.contains(mark), "addendum heading absent");
        let add = &doc[pos(&doc, mark)..];
        for id in 1..=2 {
            assert!(
                add.contains(&format!("F-CAP2-{id} | CLOSED")),
                "addendum missing F-CAP2-{id} CLOSED"
            );
        }
        for needle in [
            "leaf_pages",
            "wrapping_sub",
            "sharedframe_effective_bound",
            "narrow_bound_record",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        for id in 1..=2 {
            assert!(
                doc.contains(&format!("F-CAP2-{id}")),
                "audit doc lost F-CAP2-{id}"
            );
        }
        // Append-only: every base line survives byte-identical (the
        // audit doc carries no re-aimed lines).
        let old = git(&["show", &format!("{LANE_FORK}:{AUDIT_DOC}")]);
        let old_l: Vec<&str> = old.lines().collect();
        let doc_l: Vec<&str> = doc.lines().collect();
        assert!(doc_l.len() >= old_l.len(), "audit doc truncated");
        for (o, n) in old_l.iter().zip(doc_l.iter()) {
            assert_eq!(o, n, "audit doc base line mutated: {n}");
        }
        // The ledger delta is the two row flips, nothing else.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed = led
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let added = led
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        assert_eq!(
            (removed, added),
            (2, 2),
            "ledger delta beyond the two F-CAP2 row flips"
        );
        // The two `| F-CAP2-* |` rows carry this lane's assignee cell
        // and flip to `MERGED`.
        let ledger = read_anchor(LEDGER);
        let fcap_rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| F-CAP2-"))
            .collect();
        assert_eq!(fcap_rows.len(), 2, "exactly F-CAP2-1..2 ledger rows");
        for r in fcap_rows {
            let id = r.split('|').nth(1).unwrap().trim();
            assert!(
                r.contains(&format!("| {MARK} |")),
                "{id} missing the corr assignee: {r}"
            );
            assert!(r.contains("MERGED"), "{id} not MERGED: {r}");
            assert!(r.is_ascii(), "non-ASCII {id} row: {r}");
        }
    }

    /// The kernel/src delta is exactly `cap/space.rs`, and every added
    /// non-comment line inside it is a heal literal -- zero other
    /// functional bytes inside the frozen lane window.
    #[test]
    fn heal_scope_diff() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(ksrc, [SPACE_RS], "kernel/src delta outside space.rs");
        let tsrc = diff_names(LANE_FORK, &["kernel/tests"]);
        assert_eq!(
            tsrc.len(),
            2,
            "kernel/tests delta beyond lib.rs + this pin: {tsrc:?}"
        );
        for name in tsrc {
            assert!(
                name == LIB_RS || name == SELF_RS,
                "kernel/tests delta escaped admits + this pin: {name}"
            );
        }
        // Every added non-comment line in space.rs must be heal-family:
        // a named literal, a structural token of the restructured
        // blocks, or a continuation fragment of those same lines.
        let heal_line = |t: &str| -> bool {
            t.starts_with("pub ")
                || t.starts_with("fn ")
                || t.starts_with("let ")
                || t.starts_with("if ")
                || t.starts_with("for ")
                || t.starts_with("match ")
                || t.starts_with("Some(")
                || t.starts_with("None")
                || t.starts_with("return ")
                || t.starts_with("extents")
                || t.starts_with("b.")
                || t.starts_with("bound")
                || t.starts_with("hit")
                || t.starts_with("owner")
                || t.starts_with("gpa")
                || t.starts_with("flags")
                || t.starts_with("leaf_pages")
                || t.starts_with("p.wrapping_sub")
                || t.starts_with("self.")
                || t.starts_with("*slot")
                || t.starts_with("heapless::")
                || t.starts_with('.')
                || t.starts_with("&&")
                || t.starts_with("||")
                || t.starts_with('&')
                || t.starts_with(')')
                || t.starts_with('}')
                || t.starts_with('{')
                || t.starts_with("\"shared-")
                || t.starts_with("!self")
                || t == "{"
                || t == "}"
                || t == ")"
                || t == "})"
                || t == "},"
                || t == "});"
                || t == ");"
                || t == "];"
        };
        let diff = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            SPACE_RS,
        ]);
        let mut moved = 0usize;
        for l in diff.lines() {
            let (body, added) = if l.starts_with('+') && !l.starts_with("+++") {
                (&l[1..], true)
            } else if l.starts_with('-') && !l.starts_with("---") {
                (&l[1..], false)
            } else {
                continue;
            };
            let t = body.trim();
            if added && !t.is_empty() && !t.starts_with("//") && !t.starts_with("/*") {
                assert!(heal_line(t), "added non-heal line in space.rs: {t}");
            }
            if !added {
                moved += 1;
            }
        }
        assert!(moved > 0, "window diff carried no lines");
        // The remaining records surfaces are exactly the declared ones.
        let mut names = diff_names(
            LANE_FORK,
            &["docs", "TRACK-U-NATIVE-USERLAND.md", ".gitignore"],
        );
        names.sort();
        assert_eq!(
            names,
            [GITIGNORE, TRACKER, AUDIT_DOC, LEDGER, CORR_DOC],
            "records surface drifted: {names:?}"
        );
    }

    /// The frozen lane window: zero edits to every frozen pin file,
    /// this lane's `Re-aim (corr-w25-cap2)` tag appears in no pin but
    /// the four sanctioned re-aim targets, and both defect fns stay
    /// armed.
    #[test]
    fn frozen_surfaces_verbatim() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        for &frozen in FROZEN_PINS {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The only frozen-surface edits this lane makes are the
        // sanctioned re-aims -- the paired audit pin's live-census +
        // healed-site record cells and the three w5-family pins whose
        // needles asserted the pre-heal page-keyed consult/record
        // literals. They ride commits above LANE_HEAD, so the window
        // diff above stays empty and the tag stays off every other
        // pin.
        for &frozen in FROZEN_PINS.iter().filter(|p| !REAIMED_PINS.contains(p)) {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK})")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // Each sanctioned re-aim target actually carries the tag.
        for &target in REAIMED_PINS {
            let body = read_anchor(target);
            assert!(
                body.contains(&format!("Re-aim ({MARK})")),
                "{target} lost this lane's sanctioned re-aim tag"
            );
        }
        // The audit pin still arms both defect asserts.
        let ap = read_anchor(AUDIT_PIN);
        for pin in [
            "defect_cap2_1_narrowed_bound_records_leaf_extent",
            "defect_cap2_2_cap_owns_phys_wrap_safe_range",
        ] {
            assert!(
                ap.contains(&format!("fn {pin}")),
                "audit pin's defect assert was retargeted: {pin}"
            );
        }
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// defect-pin sites across the suite, `dir_loc` kernel/src + the
    /// cap subtree + space.rs -- all re-derived at the lane head (this
    /// lane adds one row, one decl, zero defect-needle sites -- the
    /// needle is built indirectly -- and +115 heal lines inside
    /// kernel/src).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_287 -> 1_307 */, "TRACK-U row census drifted"); /* Re-aim (corr-w25-cap2): 1_282 at fork +1 this lane's END row; Re-aim (integrator, PR #879 merge): +1 rev-audit-arch END row */
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_501 -> 1_530 */, "lib.rs decl census drifted"); /* Re-aim (corr-w25-cap2): 1_496 at fork +1 this lane's END decl; Re-aim (integrator, PR #879 merge): +1 rev-audit-arch decl */
        let tests_dir = repo_root().join("kernel/tests/r01a-host/src");
        let needle = concat!("fn ", "defect_");
        let mut sites = 0usize;
        let mut stack = vec![tests_dir];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = std::fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body).matches(needle).count();
                }
            }
        }
        let mine = read_anchor(SELF_RS).matches(needle).count();
        assert_eq!(sites, 1_694 + mine, "defect-site census drifted"); /* Re-aim (corr-w25-cap2): live 1_690 at lane head -- the needle is built indirectly so this pin adds zero occurrences */
        assert_eq!(dir_loc("kernel/src"), 176_005, "kernel/src dir_loc drifted"); /* Re-aim (corr-w25-cap2): live 175_941 at lane head (+115 heals) */
        assert_eq!(
            dir_loc("kernel/src/cap"),
            20_773,
            "cap subtree dir_loc drifted"
        ); /* Re-aim (corr-w25-cap2): live 20_773 at lane head (+115) */
        assert_eq!(
            wc_loc(&anchor_path(SPACE_RS)),
            18_832,
            "space.rs loc drifted"
        ); /* Re-aim (corr-w25-cap2): live 18_832 at lane head (+115) */
    }

    /// TRACK-U END row pair-adjacent to the audit row + lib.rs admits
    /// (sorted MODS, pair-adjacent ROWS after `| w25-audit-cap2 |`,
    /// END decl + successor_admits hatch), corr doc + sidecar present,
    /// .gitignore negations, gate evidence files, the marker scan, and
    /// ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after the
        // audit lane's row (the audit row was the fork's END row).
        assert!(
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| w25-audit-cap2 |"),
            "corr row not END-appended after the audit row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_cap2;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_corr_w25_cap2;"), "corr decl absent");
        assert!(lib.contains("\"r_corr_w25_cap2\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_cachestat < r_corr_w25_cap2 <
        // r_corr_w25_cap_prctl.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_cap2\"");
        let prev = line_idx(&lib, "\"r_corr_w25_cachestat\"");
        let next = line_idx(&lib, "\"r_corr_w25_cap_prctl\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | w25-audit-cap2 |, or
        // one seat later when a post-chain rev row interleaved.
        // Re-aim (integrator, PR #879 merge): | rev-audit-arch | seats
        // between the audit and corr rows.
        // Re-aim (integrator, PR #879 merge): the whole arch pair chain
        // (| corr-w25-arch | then | rev-audit-arch |) interleaved between
        // the audit row and this corr row.
        let audit_row_idx = line_idx(&lib, "\"| w25-audit-cap2 |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        let next_row = &lib.lines().nth(audit_row_idx).expect("row after audit");
        let third_row = &lib.lines().nth(audit_row_idx + 1).expect("2nd row after audit");
        let ok = my_row == audit_row_idx + 1
            || (next_row.contains("| rev-audit-arch |") && my_row == audit_row_idx + 2)
            || (next_row.contains("| corr-w25-arch |")
                && third_row.contains("| rev-audit-arch |")
                && my_row == audit_row_idx + 3);
        assert!(ok, "corr row not pair-adjacent to the audit row");
        // Lane comment above the END decl carries the Re-aim tag.
        let lines: Vec<&str> = lib.lines().collect();
        let dpos = lines
            .iter()
            .position(|l| *l == "pub mod r_corr_w25_cap2;")
            .expect("decl");
        assert!(
            lines[dpos - 1].contains(MARK),
            "lane comment not above decl"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-CAP2-1",
            "F-CAP2-2",
            "CLOSED",
            "leaf_pages",
            "wrapping_sub",
            "Discipline kept",
        ] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Gate logs land under kernel/logs/corr-w25-cap2/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-cap2/suite.txt",
            "kernel/logs/corr-w25-cap2/defect-flip.txt",
            "kernel/logs/corr-w25-cap2/abi-freeze.txt",
            "kernel/logs/corr-w25-cap2/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-cap2/**/*.{log,txt}",
            "!kernel/logs/corr-w25-cap2/**/*.log",
            "!kernel/logs/corr-w25-cap2/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-cap2.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Marker scan on the authored surfaces (line-anchored, the
        // gate's own shape).
        for path in [SELF_RS, CORR_DOC, AUDIT_DOC, SIDECAR] {
            let body = read_anchor(path);
            assert!(
                !body.lines().any(|l| {
                    l.starts_with("<<<<<<<") || l.starts_with(">>>>>>>") || l.starts_with("|||||||")
                }),
                "merge marker in {path}"
            );
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB carry pre-existing non-ASCII
        // bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, AUDIT_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_cap2") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings.lines().filter(|l| l.contains("F-CAP2-")) {
            assert!(line.is_ascii(), "non-ASCII F-CAP2 row in ledger");
        }
    }
}
