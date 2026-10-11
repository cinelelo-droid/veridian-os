//! r_w25_audit_cap_unwind -- lane w25-audit-cap-unwind (branch
//! devin/1791669034-w25-audit-cap-unwind): the records-only hostile
//! audit of `CapabilitySpace::interrupt_msi_bind`'s three unwind arms
//! in `kernel/src/cap/space.rs`, pinned at the lane's frozen base
//! `bed02437b5272121e0bd2ccb6c01b7ca654ed47a` (the origin/wave1-
//! integration tip the lane rides on; the audited SHA is the pinned
//! base itself, the window above it is records-only).
//!
//!   * Scope: the three post-mint refusal arms (`msi_insert` Err,
//!     `insert_derived_cap` Err, `ownership::bind_cap` Err), each
//!     running `if !release_msi_route(&route) { serial residue }`
//!     followed by an UNCONDITIONAL `msi_vector_free(vector)` --
//!     verified verbatim at the frozen base; plus read-only traces
//!     into `release_msi_route`'s verdict contract (owner-mismatch
//!     early-return vs IEC-failure post-band-free), `derive_cdt_node`
//!     CDT exhaustion, and `bindings.bind` `DeviceCapacityExceeded`
//!     (`MAX_DEVICE_BINDINGS` = 256).
//!   * Verdict: 0c / 0M / 0m / 1n -- F-SB2-5 (n) OPEN. Same defect
//!     class as F-SB2-4's two abi.rs callers (healed in the corr PR);
//!     distinct from F-SD-6 (residue log only), F-IO-2 (callee
//!     verdict), and the class2-r2/r3 drain comparator. Findings in
//!     `docs/tracku/reviews/w25-audit-cap-unwind.md` +
//!     `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-cap-unwind`.
//!   * The `defect_capunwind` fn pins the healed shape (free under
//!     the release `else`) at all three sites -- expected-red until
//!     the corrective PR lands; the true-release refusal reachability
//!     tests (CDT exhaustion, binding-table capacity) are green
//!     controls proving arms 2 and 3 are REACHED by a real caller and
//!     that `true` frees; the `msi_insert` late-Err arm stays a
//!     defensive/disclosed-theoretical arm under `SYS_INTERRUPT_MSI_BIND`'s
//!     `CAP_SPACE` span; the false-verdict retention is pinned
//!     lexically plus a labeled abstract-contract proxy + source-site checks -- no
//!     dynamic-IEC claim on host.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/reviews/w25-audit-cap-unwind.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_audit_cap_unwind.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const BASE: &str = "bed02437b5272121e0bd2ccb6c01b7ca654ed47a";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records commit that fills this constant rides above it and
    /// is not counted as the lane's authored surface.
    const CONTENT_HEAD: &str = "75031d21009f153cc0364322c48c3b5e41602bbb";

    /// Comment-stripped code: `//` line comments removed line-wise so
    /// prose can never satisfy a needle (same convention the sibling
    /// audit pins use -- `//` inside a string literal is not present
    /// in any scoped surface here).
    fn strip_comments(code: &str) -> String {
        code.lines()
            .map(|l| l.split("//").next().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The REAL `interrupt_msi_bind` scope -- the door impl at :5252
    /// (`#[cfg(any(feature = "virtio", test))]`) takes `root_cnode`
    /// while the non-virtio stub at :5690 takes `_root_cnode`;
    /// anchoring on the non-underscore parameter name keeps the two
    /// bodies distinct. The scope runs to `unwind_msi_route` (:5662),
    /// the helper defined right after the door.
    fn msi_bind_scope() -> String {
        let s = read_anchor(CAP_SPACE);
        let f = s
            .find("pub(crate) fn interrupt_msi_bind(\n        &mut self,\n        root_cnode")
            .expect("interrupt_msi_bind signature drifted");
        let tail = &s[f..];
        let end = tail
            .find("fn unwind_msi_route")
            .expect("unwind_msi_route boundary drifted");
        tail[..end].to_string()
    }

    /// One arm's scope, sliced from a start marker to the closing
    /// `return Err(..)` of that arm (the free + return are the last
    /// statements of each arm).
    fn arm_scope<'a>(scope: &'a str, start_marker: &str, end_marker: &str) -> &'a str {
        let p = scope
            .find(start_marker)
            .unwrap_or_else(|| panic!("arm start drifted: {start_marker}"));
        let tail = &scope[p..];
        let e = tail
            .find(end_marker)
            .unwrap_or_else(|| panic!("arm end drifted: {end_marker}"));
        &tail[..e + end_marker.len()]
    }

    const ARM1_START: &str = "if let Err(err) = msi_insert {";
    const ARM1_END: &str = "return Err(err);";
    const ARM2_START: &str =
        "Err(err) => {\n                    Self::unwind_msi_route(vector, claim_key);";
    const ARM2_END: &str = "return Err(MsiBindError::CapPlumbing(err));";
    const ARM3_START: &str =
        "if ownership::bind_cap(installed.cdt_node, installed.cdt_gen, device, bound_gen)";
    const ARM3_END: &str =
        "return Err(MsiBindError::CapPlumbing(\"MSI bind claim linkage failed\"));";

    fn arms() -> [(String, String); 3] {
        let scope = msi_bind_scope();
        [
            (
                arm_scope(&scope, ARM1_START, ARM1_END).to_string(),
                "msi_insert".to_string(),
            ),
            (
                arm_scope(&scope, ARM2_START, ARM2_END).to_string(),
                "insert_derived_cap".to_string(),
            ),
            (
                arm_scope(&scope, ARM3_START, ARM3_END).to_string(),
                "bind_cap".to_string(),
            ),
        ]
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-cap-unwind",
            "bed02437b",
            "0c / 0M / 0m / 1n",
            "F-SB2-5",
            "Per-arm reachability",
            "Honest negatives",
            "Coverage matrix",
            "## Gates",
            "5554/5559",
            "5580/5585",
            "5599/5604",
        ] {
            assert!(d.contains(needle), "review doc missing {needle}");
        }
    }

    /// AUDIT_FINDINGS carries the lane section with the F-SB2-5 row
    /// recorded OPEN (or MERGED after the integrator flips it).
    #[test]
    fn findings_row_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-cap-unwind"),
            "AUDIT_FINDINGS missing ### w25-audit-cap-unwind"
        );
        let sec = f.find("### w25-audit-cap-unwind").expect("section");
        let tail = &f[sec..];
        let at = tail.find("| F-SB2-5 |").expect("missing F-SB2-5 row");
        let line = tail[at..].lines().next().expect("row line");
        assert!(
            line.ends_with("| OPEN |") || line.ends_with("| MERGED |"),
            "F-SB2-5 row not OPEN/MERGED: {line}"
        );
    }

    /// The lane's lib.rs admits are present and sorted (MODS +
    /// ROWS), with the END decl + TRACK-U row + .gitignore
    /// negations.
    #[test]
    fn lib_and_records_admits() {
        let l = read_anchor(LIB);
        let mods = l.find("const MODS").expect("MODS");
        let m = &l[mods..];
        let a = m.find("\"r_w25_aio\"").expect("sorted predecessor");
        let b = m
            .find("\"r_w25_blk_write_path\"")
            .expect("sorted successor");
        let mine = m.find("\"r_w25_audit_cap_unwind\"").expect("MODS seat");
        assert!(a < mine && mine < b, "MODS seat unsorted");
        let rows = l.find("const ROWS").expect("ROWS");
        let r = &l[rows..];
        let ra = r.find("\"| w25-aio-rev |\"").expect("ROWS predecessor");
        let rb = r
            .find("\"| w25-audit-capspace |\"")
            .expect("ROWS successor");
        let rm = r.find("\"| w25-audit-cap-unwind |\"").expect("ROWS seat");
        assert!(ra < rm && rm < rb, "ROWS seat unsorted");
        assert!(
            l.contains("pub mod r_w25_audit_cap_unwind;"),
            "END decl missing"
        );
        let t = read_anchor(TRACKER);
        assert!(
            t.contains("| w25-audit-cap-unwind |"),
            "TRACK-U END row missing"
        );
        let g = read_anchor(GITIGNORE);
        assert!(
            g.contains("!kernel/logs/audit-cap-unwind/"),
            ".gitignore negation missing"
        );
        assert!(
            g.contains("!kernel/logs/solo-integration/audit-cap-unwind.cmd.txt"),
            ".gitignore sidecar negation missing"
        );
        let me = read_anchor(SELF_RS);
        assert!(!me.is_empty(), "self unreadable");
        // US-ASCII self-check: authored file must be plain ASCII.
        assert!(
            me.is_ascii(),
            "own pin must stay US-ASCII (no smart dashes/box chars)"
        );
    }

    /// Green re-derivation: each of the three arms currently runs
    /// `if !release_msi_route(&route) { residue }` followed by an
    /// UNCONDITIONAL `msi_vector_free(vector)` -- the defective shape
    /// the corrective must replace (kept honest on comment-stripped
    /// scopes so comments can't satisfy the needles).
    #[test]
    fn capunwind_arms_verbatim() {
        for (arm, name) in arms() {
            let s = strip_comments(&arm);
            assert!(
                s.contains("release_msi_route(&route)"),
                "{name} arm: release call drifted"
            );
            assert!(
                s.contains("msi_vector_free(vector)"),
                "{name} arm: vector free drifted"
            );
            assert!(s.contains("return Err"), "{name} arm: Err arm drifted");
        }
    }

    /// F-SB2-5 (n) -- EXPECTED-RED. The heal keeps the failed-release
    /// residue log and moves `msi_vector_free(vector)` under the
    /// release verdict's `else` arm: `true` frees, `false` (owner-
    /// mismatch OR IEC-failure) keeps the vector reserved instead of
    /// recycling a live-or-un-reverted vector. Asserts per arm that
    /// the free sits inside an `else` branch of the release `if` --
    /// absent today, so this pin stays armed until the corrective
    /// lands (it must not flip via any other arm gaining an `else`
    /// first: each arm is checked independently).
    #[test]
    fn defect_capunwind() {
        for (arm, name) in arms() {
            let s = strip_comments(&arm);
            let free_at = s
                .find("msi_vector_free(vector)")
                .unwrap_or_else(|| panic!("{name} arm: free drifted"));
            let else_at = s[..free_at].rfind("} else {");
            let released_shape = else_at
                .map(|e| {
                    // The free is gated when an `else` opens AFTER the
                    // release call and the free lands inside that
                    // else (before the arm's closing brace run).
                    let rel = s.find("release_msi_route(&route)").expect("release");
                    rel < e && e < free_at
                })
                .unwrap_or(false);
            assert!(
                released_shape,
                "F-SB2-5 healed: the {name} arm frees the vector only under the release else -- today it frees unconditionally"
            );
        }
    }

    /// Advisory lexical pin: arm 1's `msi_insert` late-Err is
    /// defensive under the current lock set -- `SYS_INTERRUPT_MSI_BIND`
    /// holds `CAP_SPACE` across the whole bind door (precheck ->
    /// mint -> publish -> unwind), so a late duplicate/full Err has
    /// no demonstrated SMP reachability. Asserts the door span
    /// literally (lexical, NOT a hold-lifetime proof) plus the arm's
    /// presence.
    #[test]
    fn capunwind_insert_arm_disclosed_defensive() {
        let scope = msi_bind_scope();
        assert!(
            scope.contains("if let Err(err) = msi_insert {"),
            "msi_insert Err arm absent"
        );
        let m = read_anchor(SYSCALL_MOD);
        let door = m
            .find("SYS_INTERRUPT_MSI_BIND => {")
            .expect("SYS_INTERRUPT_MSI_BIND arm drifted");
        let near = &m[door..door + 2_000.min(m.len() - door)];
        let cap = near.find("CAP_SPACE").expect("arm lost CAP_SPACE");
        let call = near
            .find("interrupt_msi_bind")
            .expect("arm lost interrupt_msi_bind");
        assert!(
            cap < call,
            "advisory: CAP_SPACE must precede interrupt_msi_bind"
        );
    }

    /// Labeled abstract-contract proxy + source-site checks (NO
    /// dynamic-IEC or host false-verdict claim): the arm contract
    /// transcribed with the
    /// release result as a parameter -- the desired contract is
    /// release=true frees, release=false retains. The model is
    /// self-consistent (green); the production flip is owned by
    /// `defect_capunwind`'s lexical needles.
    #[test]
    fn capunwind_model_proxy_false_verdict_retains() {
        // Contract transcription: residue on !release, free gated.
        // mirrors `if !release { residue } else { free }` -- returns
        // whether the vector was freed.
        fn arm_model(release: bool) -> bool {
            release
        }
        assert!(arm_model(true), "release=true must free the vector");
        assert!(
            !arm_model(false),
            "release=false must RETAIN the vector (owner-mismatch or IEC-failure)"
        );
        // The model mirrors the production arm's real pieces.
        for (arm, name) in arms() {
            let s = strip_comments(&arm);
            assert!(
                s.contains("release_msi_route(&route)") && s.contains("msi_vector_free"),
                "{name} arm: model source drifted"
            );
        }
    }

    /// The lane's authored window BASE..CONTENT_HEAD stays confined
    /// to records surfaces (own doc + findings ledger + tracker +
    /// pin + lib admits + .gitignore + own logs); the window is
    /// FROZEN on the literal CONTENT_HEAD so later foreign merges
    /// can't trip the allowlist. git exit status checked before
    /// parsing.
    #[test]
    fn capunwind_scope_records_only() {
        assert_ne!(CONTENT_HEAD, "PENDING_CONTENT_HEAD", "records pin unbound");
        let out = Command::new("git")
            .args(["diff", "--name-only", &format!("{BASE}..{CONTENT_HEAD}")])
            .current_dir(repo_root())
            .output()
            .expect("git diff");
        assert!(
            out.status.success(),
            "git diff failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let files: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.to_string())
            .collect();
        let allowed = |f: &str| -> bool {
            f == GITIGNORE
                || f == TRACKER
                || f == DOC
                || f == FINDINGS
                || f == LIB
                || f == SELF_RS
                || f.starts_with("kernel/logs/audit-cap-unwind/")
                || f == "kernel/logs/solo-integration/audit-cap-unwind.cmd.txt"
        };
        assert!(
            !files.is_empty(),
            "frozen window empty -- CONTENT_HEAD must name the lane's content commit"
        );
        for f in &files {
            assert!(allowed(f), "scope window carries non-records file {f}");
        }
    }

    /// Live census cells -- the recount the TRACK-U row and the doc
    /// advertise; drift flips this pin red (each merge re-aims).
    #[test]
    fn census_cells_live() {
        let t = read_anchor(TRACKER);
        let rows = t.matches("\n| ").count() + usize::from(t.starts_with("| "));
        let l = read_anchor(LIB);
        let decls = l.matches("pub mod ").count();
        let sites = {
            let mut count = 0u64;
            let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d).expect("dir") {
                    let p = e.expect("dirent").path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                        let bytes = std::fs::read(&p).unwrap_or_default();
                        let text = String::from_utf8_lossy(&bytes);
                        count += text.matches("fn defect_").count() as u64;
                    }
                }
            }
            count
        };
        /* Re-aim (w25-audit-cap-unwind) merge-123a2ebdc: live recount at merged tip */
        assert_eq!(rows, 1_294, "TRACK-U rows drifted");
        assert_eq!(decls, 1_541, "lib decls drifted");
        assert_eq!(sites, 1_711, "defect sites drifted");
    }
}

#[cfg(test)]
mod reachability {
    //! Real-caller true-release refusal tests: prove arms 2 and 3 are
    //! REACHED by an actual `interrupt_msi_bind` caller on host and
    //! that a `true` release verdict frees the vector (the correct
    //! arm behaviour both before and after the F-SB2-5 heal). The
    //! fixtures reset the surfaces they touch (ownership, claim tree,
    //! registry, orphan queue, MSI vector pool, CDT, iommu manager,
    //! door MCFG) under `HARNESS_TEST_LOCK`; `BOOT_INFO` is re-seeded
    //! by `setup_usable_ram` and left installed (the sibling harness
    //! convention -- no pre-existing value exists to restore).
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::iommu::{IommuBackendKind, IommuUnit};
    use crate::mm::address::PhysAddr;
    use crate::pci::device::Bdf;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DeviceId, DeviceTree, DeviceType, IommuIrState, PciMsiCapabilityEvidence, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership::{self, ClaimRecordState};
    use crate::syscall::{
        msi_vector_allocated_count, msi_vector_is_allocated, BOUND_INTERRUPTS, MSI_VECTOR_BASE,
        MSI_VECTOR_TOP, ORPHANED_MSI_ROUTES,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const MSI_BDF: (u8, u8, u8) = (0, 5, 0);
    const BASE_SLOT: u64 = 10;
    const NOTIF_SLOT: u64 = 40;
    const OUT_SLOT: u64 = 44;
    const ANCHOR_SLOT: u64 = 60;
    const TARGET_CPTR: u64 = 70;
    const ECAM_BASE: u64 = 0xE000_0000;

    fn pci_bdf((bus, device, function): (u8, u8, u8)) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("pci bdf")
    }

    fn kernel_bdf((bus, device, function): (u8, u8, u8)) -> Bdf {
        Bdf {
            segment: 0,
            bus,
            device,
            function,
        }
    }

    fn dev(bdf: (u8, u8, u8)) -> DeviceId {
        DeviceId::Pci(pci_bdf(bdf))
    }

    fn claim_target(bdf: (u8, u8, u8)) -> u64 {
        ((bdf.0 as u64) << 16) | ((bdf.1 as u64) << 11) | ((bdf.2 as u64) << 8)
    }

    const MSI_EVIDENCE: PciMsiCapabilityEvidence = PciMsiCapabilityEvidence {
        msi_offset: Some(0x50),
        msix_offset: Some(0xB0),
        list_malformed: false,
    };

    fn msi_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                dev(MSI_BDF),
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsiX {
                    bdf: pci_bdf(MSI_BDF),
                    table_entry: 0,
                },
            )
            .try_with_msi_capability(MSI_EVIDENCE)
            .unwrap(),
        )
        .unwrap();
        Box::leak(Box::new(tree))
    }

    fn install_covering_unit(band_base: u32, band_entries: u32) {
        crate::iommu::test_reset_iommu_manager();
        let mut unit = IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, false);
        unit.add_scope_device(kernel_bdf(MSI_BDF));
        unit.ir = IommuIrState::enabled(&[0x28, 0x30, 0x38, 0x40]).expect("ir state");
        unit.tables.intel_ir = Some(crate::iommu::tables::IntelIrTable {
            base: PhysAddr::new(0xDEAD_0000),
            size_sel: 7,
        });
        unit.irte_band = crate::iommu::intel_ir::IrteBand::new(band_base, band_entries);
        crate::iommu::test_install_iommu_unit(unit);
    }

    fn install_door_mcfg() {
        let entries = heapless::Vec::from_slice(&[crate::acpi::mcfg::McfgEntry {
            base_address: ECAM_BASE,
            segment_group: 0,
            start_bus: 0,
            end_bus: 0xff,
        }])
        .expect("one mcfg entry");
        crate::pci::ecam::install_door_mcfg(&crate::acpi::mcfg::McfgTable { entries });
    }

    /// Resets the surfaces this pin touches, on entry and exit:
    /// ownership, claim device tree, registry, orphan queue, the real
    /// MSI vector pool, CDT, iommu manager, and the door MCFG.
    /// Honest limit: `BOOT_INFO` is re-seeded per `claim_space` and
    /// left installed on drop (the sibling harness convention -- no
    /// pre-existing value exists to restore under this suite).
    struct MsiFixture;
    impl MsiFixture {
        fn setup() -> Self {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = Some(msi_tree());
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            ORPHANED_MSI_ROUTES.lock().clear();
            for vector in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
                crate::syscall::msi_vector_free(vector);
            }
            crate::iommu::test_reset_iommu_manager();
            CDT.lock().init(2048);
            install_door_mcfg();
            MsiFixture
        }
    }
    impl Drop for MsiFixture {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            ORPHANED_MSI_ROUTES.lock().clear();
            for vector in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
                crate::syscall::msi_vector_free(vector);
            }
            crate::iommu::test_reset_iommu_manager();
            crate::pci::ecam::reset_door_mcfg();
            CDT.lock().init(2048);
        }
    }

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    fn claim_space() -> (Box<CapabilitySpace>, Capability, u64) {
        setup_usable_ram();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(8).expect("root CNode");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .register_root_profile(root_handle, RootCspaceProfile::SystemManager)
            .expect("profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("root self cap");
        let target = space.test_create_cnode(8).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile");
        space
            .test_insert_cap(
                root,
                TARGET_CPTR as usize,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target cap in caller root");
        (space, caller_cap, target)
    }

    /// Reach arm 2 (`insert_derived_cap` Err): exhaust the CDT before
    /// the bind so `derive_cdt_node` returns Err after the route is
    /// minted -- no CDT-capacity preflight exists upstream. Asserts
    /// the bind reports `CapPlumbing`, the unwind's true release
    /// freed the vector, and no binding leaks into BOUND_INTERRUPTS.
    #[test]
    fn reach_insert_derived_cap_cdt_exhaustion() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let _f = MsiFixture::setup();
        let (mut space, caller_cap, target) = claim_space();
        install_covering_unit(0xC0, 0x100);
        let claim_gen = space
            .device_claim(
                &caller_cap,
                claim_target(MSI_BDF),
                TARGET_CPTR,
                BASE_SLOT,
                0,
                ANCHOR_SLOT,
            )
            .expect("claim succeeds");
        assert_eq!(
            ownership::claim_state(&dev(MSI_BDF)),
            Some(ClaimRecordState::Live)
        );
        space
            .test_create_notification(target, NOTIF_SLOT as usize)
            .expect("notification install");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        // Exhaust the CDT: root nodes consume the pool until
        // alloc_node returns None; the bind's own derive then fails.
        let mut filled = 0usize;
        while CDT.lock().create_root().is_some() {
            filled += 1;
        }
        assert!(filled > 0, "CDT exhaustion produced no roots");
        assert!(CDT.lock().create_root().is_none(), "CDT must be full");
        let before = msi_vector_allocated_count();
        let err = space
            .interrupt_msi_bind(target_handle, BASE_SLOT, 0, NOTIF_SLOT, 0xABCD, OUT_SLOT)
            .expect_err("bind must refuse on exhausted CDT");
        assert!(
            matches!(err, crate::cap::space::MsiBindError::CapPlumbing(_)),
            "arm 2 must surface CapPlumbing, got {err:?}"
        );
        assert_eq!(
            msi_vector_allocated_count(),
            before,
            "true release inside arm 2 must return the vector to the allocator"
        );
        assert!(
            BOUND_INTERRUPTS.lock().iter().all(|e| e.is_none()),
            "arm 2 unwind must not leak a registry binding"
        );
        drop(_f);
        drop(_g);
        let _ = claim_gen;
    }

    /// Reach arm 3 (`ownership::bind_cap` Err): fill the binding
    /// table to `MAX_DEVICE_BINDINGS` (256) with distinct cdt_node
    /// tuples -- an exact duplicate cannot collide with the freshly
    /// stamped handler -- so `DeviceCapacityExceeded` fires after the
    /// cap is installed. Asserts the arm's true release frees the
    /// vector and the installed edge + registry entry are unwound.
    #[test]
    fn reach_bind_cap_capacity_exceeded() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let _f = MsiFixture::setup();
        let (mut space, caller_cap, target) = claim_space();
        install_covering_unit(0xC0, 0x100);
        space
            .device_claim(
                &caller_cap,
                claim_target(MSI_BDF),
                TARGET_CPTR,
                BASE_SLOT,
                0,
                ANCHOR_SLOT,
            )
            .expect("claim succeeds");
        space
            .test_create_notification(target, NOTIF_SLOT as usize)
            .expect("notification install");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        // Fill the binding table to refusal: the claim install path
        // already consumed some slots, so fill until the first
        // DeviceCapacityExceeded -- the residual capacity is asserted
        // rather than assumed.
        let filler_dev = dev((0, 6, 0));
        let mut filled = 0usize;
        loop {
            match ownership::bind_cap(
                1_000_000 + filled as u32,
                1,
                filler_dev,
                0xFFFF_0000 + filled as u32,
            ) {
                Ok(()) => filled += 1,
                Err(_) => break,
            }
        }
        assert!(
            filled < ownership::MAX_DEVICE_BINDINGS,
            "claim install must leave at least one binding slot taken -- filled={filled}"
        );
        let before = msi_vector_allocated_count();
        let err = space
            .interrupt_msi_bind(target_handle, BASE_SLOT, 0, NOTIF_SLOT, 0xABCD, OUT_SLOT)
            .expect_err("bind must refuse on full binding table");
        assert!(
            matches!(err, crate::cap::space::MsiBindError::CapPlumbing(_)),
            "arm 3 must surface CapPlumbing, got {err:?}"
        );
        assert_eq!(
            msi_vector_allocated_count(),
            before,
            "true release inside arm 3 must return the vector to the allocator"
        );
        assert!(
            BOUND_INTERRUPTS.lock().iter().all(|e| e.is_none()),
            "arm 3 unwind must not leak a registry binding"
        );
        drop(_f);
        drop(_g);
    }
}
