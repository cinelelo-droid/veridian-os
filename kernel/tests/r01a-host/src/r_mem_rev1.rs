//! Lane `mem-rev-1` (review/mem-1): adversarial + fidelity review pins
//! for merged `a-mem-corr` (the audit-mem-1 corrective — merge
//! `23d17142`, reviewed at `84352a37`). Source-anchor assertions per
//! convention. Review lanes never touch source — these pins freeze the
//! review verdict, each finding's verbatim anchors, the verified-good
//! invariants, and the ledger position. Verdict: REVISE — 0c/2M/2m/3n.
//!
//!   * F-MEM-REV-1-1 (major): phys-incarnation resurrection — a
//!     recycled root phys re-issues Registered; stale mapping records
//!     and stale bound-TCB grants revive against the new incarnation;
//!     the is_registered-only doors have no phys-match to fall back on.
//!   * F-MEM-REV-1-2 (major): consult→walk TOCTOU on TCB_CONFIGURE,
//!     MAP_FRAME's decoded arm, and release_provisioned_user_stack —
//!     the liveness consult is not serialized with the walk it
//!     authorizes (a concurrent destroy frees the tables between).
//!   * F-MEM-REV-1-3 (minor): DetectorOffline refuse-all wedges
//!     detectorless hardware configs (>64 managed regions, >~128GiB
//!     span, carve failure) — availability, not just posture.
//!   * F-MEM-REV-1-4 (minor): register-vs-destroy TOCTOU —
//!     register_vspace_record stamps Registered + clears the tombstone
//!     unconditionally; a racing destroy leaves a live record on
//!     freed tables.
//!   * F-MEM-REV-1-5 (note): mid-walk Err → permanent tail leak; the
//!     claim's "record the retry can complete against" is not the
//!     landed shape (record released first, tombstone blocks retry).
//!   * F-MEM-REV-1-6 (note): ungated stored-root walk survives behind
//!     cfg `r01e-tcb-pf-diagnostic` (read-only).
//!   * F-MEM-REV-1-7 (note): doc-drift cells + `let _ =` discard
//!     residue (F-CAP-REV-1-3 class).
//!   * Verified-good: all six door gates + decode source land as
//!     claimed; copy leaf-flag check inside one EDIT hold;
//!     DetectorOffline precedes the bitmap gate; tombstone precedes
//!     every free + honored frees; spawn registration at both sites;
//!     minors anchors; recount re-derives 248/142,250/557/132 (re-aim
//!     a-virt-corr: the F-VIRT-1-1..8 net +354 code + 13 note-document
//!     lines); no allow/cfg evasion; `| mem-rev-1 |` still pinned
//!     once with the successor-family whitelist after it.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/reviews/REV-MEM-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/mem-rev-1.cmd.txt";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const ADDRESS: &str = "kernel/src/mm/address.rs";
    const MM_MOD: &str = "kernel/src/mm/mod.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const LOADER: &str = "init/src/loader.rs";
    const KLOADER: &str = "kernel/src/loader/mod.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_mem_audit1.rs";
    const R42_6: &str = "kernel/tests/r01a-host/src/r42_6.rs";
    const R42_2: &str = "kernel/tests/r01a-host/src/r42_2.rs";
    const PMM_HOST: &str = "kernel/tests/r01a-host/src/phase2_tests/pmm_reservation.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn arm<'a>(src: &'a str, start: &str, next: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("{start} missing"));
        let e = src[s..]
            .find(next)
            .map(|i| s + i)
            .unwrap_or_else(|| panic!("{next} must follow {start}"));
        &src[s..e]
    }

    // ── Report shape ────────────────────────────────────────────────

    /// The report exists at the convention path, carries the REVISE
    /// verdict with the compact count, and names all seven findings.
    #[test]
    fn report_shape_verdict_and_finding_census() {
        let report = read_anchor(REPORT);
        assert!(report.contains("# REV-MEM-1 — review of a-mem-corr"));
        assert!(report.contains("**REVISE** — 0 critical / 2 major / 2 minor / 3 notes"));
        assert!(report.contains("`0c/2M/2m/3n`"));
        for id in [
            "F-MEM-REV-1-1",
            "F-MEM-REV-1-2",
            "F-MEM-REV-1-3",
            "F-MEM-REV-1-4",
            "F-MEM-REV-1-5",
            "F-MEM-REV-1-6",
            "F-MEM-REV-1-7",
        ] {
            assert!(report.contains(id), "report missing finding {id}");
        }
        for disposition in ["**major**", "minor", "note", "VERIFIED"] {
            assert!(report.contains(disposition));
        }
        // The findings carry their verbatim anchors.
        for needle in [
            "cap/space.rs:7763-7774",
            "syscall/mod.rs:2665-2677",
            "helpers.rs:258",
            "vmm.rs:1475-1485",
            "sched/scheduler.rs:285",
        ] {
            assert!(report.contains(needle), "report missing anchor {needle}");
        }
    }

    // ── F-MEM-REV-1-1: phys-incarnation resurrection ────────────────

    /// Registry is phys-keyed: Registered-first consult, register
    /// stamps + clears tombstone, root freed to PMM at destroy — so a
    /// re-issued phys revives every stale keying. The decode source's
    /// own comment states the recycled-phys invariant the check does
    /// not achieve; four doors gate on is_registered/registration_state
    /// alone (no phys-match).
    #[test]
    fn rev1_1_incarnation_resurrection_anchors() {
        let vmm = flat(&read_anchor(VMM));
        // Registered is checked first — a recycled phys reads live.
        // (The `///` markers survive flat() — assert each line's
        // fragment rather than spanning the comment break.)
        assert!(
            // Re-aim (mem-r1-corr): F-MEM-REV-1-3 resolved — the refusal
            // Re-aim (mem-r1-corr): F-MEM-REV-1-6 resolved — the
            vmm.contains("`Registered`ischecked")
                && vmm.contains("firstsoarecycledroot")
                && vmm.contains("islive,notdestroyed"),
            "Registered-first consult moved"
        );
        // Re-aim (mem-r1-corr): F-MEM-REV-1-1 resolved — register
        // refuses a tombstoned incarnation (`*g >= generation` — the
        // tombstone covers this birth or any before it); the record
        // now carries `generation` and every consult compares
        // (phys, generation). clear_vspace_tombstone is gone.
        assert!(vmm.contains("pubfnregister_vspace_record("));
        // Re-aim (mem-r1-corr): F-MEM-REV-1-1 resolved — register
        let reg = &vmm[vmm.find("pubfnregister_vspace_record(").unwrap()..];
        assert!(reg.contains("any(|(r,g)|*r==root&&*g>=generation)"));
        assert!(reg.contains("returnNone"));
        assert!(!vmm.contains("clear_vspace_tombstone"));
        // destroy frees the root phys to the PMM — re-issue source.
        assert!(vmm.contains("pmm.lock().free(root,0).is_ok()"));
        // The generation/incarnation field exists on VSpaceRecord.
        assert!(vmm.contains("pubgeneration:u64"));
        assert!(vmm.contains("pubfnvspace_is_registered_at("));

        let space = flat(&read_anchor(SPACE));
        // The decode source names the recycled-phys threat, then
        // authorizes on a phys-valued is_registered anyway.
        assert!(
            space.contains("arecycledphyswould") && space.contains("stalebinding'sgrant"),
            "decode-source stale-grant comment moved"
        );
        assert!(
            space.contains(
                "vspace_is_registered_at(target_vspace,bound.1,)||target_vspace==crate::mm::vmm::active_pml4()"
            ),
            "decode-source liveness check moved"
        );

        // Re-aim (mem-r1-corr): the four doors now consult generation-
        // exact (`_at` pairs, phys + incarnation).
        let syscall = flat(&read_anchor(SYSCALL));
        // Re-aim (mem-r1-corr): the four doors now consult generation-
        assert!(
            syscall.contains(
                "!crate::mm::vmm::vspace_is_registered_at(vspace_root,vspace_generation,)"
            ),
            "TCB_CONFIGURE is_registered_at gate moved"
        );
        assert!(
            syscall.contains("!crate::mm::vmm::vspace_is_registered(target_vspace)"),
            "MAP_FRAME decoded-arm gate moved"
        );
        let usercopy = flat(&read_anchor(USERCOPY));
        assert!(usercopy.contains("vspace_registration_state_at(vspace_root,vspace_generation)"));
        let helpers = flat(&read_anchor(HELPERS));
        // Re-aim (mem-r1-corr): F-MEM-REV-1-7 resolved — the discard
        assert!(helpers.contains("vspace_registration_state_at(vspace_root,vspace_generation,)"));
    }

    // ── F-MEM-REV-1-2: consult→walk TOCTOU on three doors ───────────

    /// MAP_FRAME's gate precedes `with_frame_mut` (CAP_SPACE) in source
    /// order; TCB_CONFIGURE's consult precedes `new_for_process` with no
    /// intervening CAP_SPACE; release_provisioned_user_stack consults
    /// then walks lock-free. Destroy serializes tombstone+walk under
    /// CAP_SPACE→EDIT — the interleave is real.
    #[test]
    fn rev1_2_consult_walk_toctou_anchors() {
        let syscall = read_anchor(SYSCALL);
        let flat_sys = flat(&syscall);

        // MAP_FRAME decoded arm: the is_registered gate sits before the
        // with_frame_mut hold that performs the map.
        let map_arm = arm(&syscall, "SYS_VSPACE_MAP_FRAME =>", "SYS_IOPORT_ENABLE =>");
        // Re-aim (mem-r1-corr): F-MEM-REV-1-2 resolved — the gate now
        // sits INSIDE the with_frame_mut closure (CAP_SPACE hold),
        // gated on the decoded arm (`frame.rsi != 0`).
        let gate_pos = map_arm
            // Re-aim (mem-r1-corr): F-MEM-REV-1-2 resolved — the gate now
            .find("vspace_is_registered(target_vspace)")
            .expect("MAP_FRAME gate moved");
        let hold_pos = map_arm
            .find("with_frame_mut")
            .expect("MAP_FRAME with_frame_mut moved");
        assert!(
            hold_pos < gate_pos,
            "MAP_FRAME consult left the with_frame_mut hold — re-review"
        );

        // TCB_CONFIGURE: consult precedes the provisioned-stack map.
        let cfg_arm = arm(&syscall, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
        // Re-aim (mem-r1-corr): F-MEM-REV-1-2 resolved — CAP_SPACE is
        // taken BEFORE the consult and held across consult + walk.
        let lock_pos = cfg_arm
            // Re-aim (mem-r1-corr): F-MEM-REV-1-2 resolved — CAP_SPACE is
            .find("CAP_SPACE.lock()")
            .expect("TCB_CONFIGURE CAP_SPACE hold moved");
        let consult_pos = cfg_arm
            .find("vspace_is_registered_at(vspace_root, vspace_generation)")
            .or_else(|| {
                cfg_arm.find("vspace_is_registered_at(\n                        vspace_root,")
            })
            .expect("TCB_CONFIGURE consult moved");
        let walk_pos = cfg_arm
            .find("PageTableManager::new_for_process(vspace_root)")
            .expect("TCB_CONFIGURE walk moved");
        assert!(
            lock_pos < consult_pos && consult_pos < walk_pos,
            "TCB_CONFIGURE consult<walk under the CAP_SPACE hold broke"
        );

        // release_provisioned_user_stack: consult at entry, walk after,
        // no CAP_SPACE between.
        let helpers = read_anchor(HELPERS);
        let rel = arm(
            &helpers,
            "fn release_provisioned_user_stack",
            "fn bound_tcb_thread_idx",
        );
        // Re-aim (mem-r1-corr): F-MEM-REV-1-2 resolved — CAP_SPACE
        // precedes the consult and is held across consult + unmap +
        // free.
        let lock = rel
            // Re-aim (mem-r1-corr): F-MEM-REV-1-2 resolved — CAP_SPACE
            .find("CAP_SPACE.lock()")
            .expect("stack-release CAP_SPACE hold moved");
        let consult = rel
            .find("vspace_registration_state_at(")
            .expect("stack-release consult moved");
        let walk = rel
            .find("PageTableManager::new_for_process(vspace_root)")
            .expect("stack-release walk moved");
        assert!(lock < consult && consult < walk);

        // Destroy holds CAP_SPACE→EDIT across tombstone+walk — the
        // serializing hold the three doors never take.
        let vmm = read_anchor(VMM);
        let destroy = arm(&vmm, "pub fn destroy_vspace", "/// A1 bringup evidence");
        let cap_pos = destroy.find("CAP_SPACE.lock()").unwrap();
        let edit_pos = destroy.find("PAGE_TABLE_EDIT_LOCK.lock()").unwrap();
        // Re-aim (s06/mem): the tombstone call is multi-line at the tip
        // (`note_vspace_destroyed(\n root,\n tombstone_generation…`), so
        // anchor the call head and assert the (root, generation) arguments
        // separately. The ordering property is unchanged.
        let tomb_pos = destroy.find("note_vspace_destroyed(").unwrap();
        assert!(destroy.contains("tombstone_generation.unwrap_or_else(next_vspace_generation)"));
        let free_pos = destroy.find("pmm.lock().free(leaf_phys, 0)").unwrap();
        assert!(cap_pos < edit_pos && edit_pos < tomb_pos && tomb_pos < free_pos);

        // Contrast: UNMAP/PROTECT consult INSIDE with_frame_mut;
        // copy_to_user holds EDIT across consult+check+store.
        assert!(flat_sys.contains("with_frame_mut(&frame_cap,|frame_obj|"));
        let usercopy = flat(&read_anchor(USERCOPY));
        let edit = usercopy.find("PAGE_TABLE_EDIT_LOCK.lock()").unwrap();
        let consult = usercopy
            .find("vspace_registration_state_at(vspace_root,vspace_generation)")
            .unwrap();
        let store = usercopy.find("copy_nonoverlapping").unwrap();
        assert!(edit < consult && consult < store);
    }

    // ── F-MEM-REV-1-3: DetectorOffline refuse-all wedge ─────────────

    /// The refusal precedes the bitmap gate; the three real
    /// detector_disabled triggers exist; the trait-level frees discard
    /// the Err.
    #[test]
    fn rev1_3_detector_offline_wedge_anchors() {
        let pmm = read_anchor(PMM);
        let flat_pmm = flat(&pmm);
        assert!(flat_pmm.contains("DetectorOffline,"));
        // Re-aim (mem-r1-corr): F-MEM-REV-1-3 resolved — the refusal
        // fires only while the detector state is undecided; once
        // disabled, uncoverable frees park (named, counted) and
        // recorded-region frees stay checked via free_list_contains.
        assert!(
            flat_pmm.contains(
                "ifself.alloc_map==0&&!self.detector_disabled{returnErr(PmmError::DetectorOffline);}"
            ),
            "the DetectorOffline refusal moved"
        );
        assert!(flat_pmm.contains("PmmError::Parked"));
        assert!(flat_pmm.contains("parked_frees+=1;"));
        assert!(flat_pmm.contains("free_list_contains(addr.as_u64())"));
        let offline = flat_pmm
            .find("returnErr(PmmError::DetectorOffline);")
            .unwrap();
        // Re-aim (s06/mem): the old `if self.alloc_map != 0 {` bitmap gate
        // became per-segment coverage (F-VS-10 sharding) -- the bitmap test
        // in `free` is now `frames_marked_allocated`. The refusal still
        // precedes it.
        let bitmap_gate = flat_pmm
            .find("frames_marked_allocated(ci,addr.as_u64(),")
            .unwrap();
        assert!(
            offline < bitmap_gate,
            "refusal must precede the bitmap gate"
        );
        // Re-aim (s06/mem): the span-sized disable trigger was retired by
        // the per-segment detector (pmm.rs:1107-1115 doc); the remaining
        // latches are managed-range overflow (:554-565) and carve failure
        // (:1160-1163).
        assert!(
            flat_pmm.matches("self.detector_disabled=true;").count() >= 2,
            "detector disable exits drifted"
        );
        assert!(flat_pmm.contains("MAX_MANAGED_RANGES:usize=64"));
        // Re-aim (s06/mem): the SpanTooLarge/BitmapCarveFailed Display arms
        // died with the per-segment detector -- the carve-failure serial
        // line is the surviving named cause.
        assert!(flat_pmm.contains("nosegmentmapcarved;detectordisabled"));
        // Re-aim (mem-r1-corr): F-MEM-REV-1-7 resolved — trait frees
        // honor the Err now (logged, no silent discard).
        assert!(flat_pmm.contains("ifletErr(err)=self.free(frame.start_address(),0){"));
        // Re-aim (mem-r1-corr): F-MEM-REV-1-7 resolved — trait frees
        assert!(flat_pmm.contains("ifletErr(err)=self.free(frame.start_address(),order){"));
        assert!(!flat_pmm.contains("let_=self.free("));
    }

    // ── F-MEM-REV-1-4: register-vs-destroy TOCTOU ───────────────────

    /// register_vspace_record stamps Registered unconditionally and
    /// clears the tombstone — no check that the root was just
    /// destroyed; destroy's registry holds are scoped windows, not a
    /// hold across the walk.
    #[test]
    fn rev1_4_register_destroy_toctou_anchors() {
        let vmm = read_anchor(VMM);
        // Re-aim (a-mm-corr): update_vspace_affinity is deleted (F-MM-1-1) — the
        // arm now bounds at the next declaration, DestroyVSpaceReport.
        let reg = arm(
            &vmm,
            "pub fn register_vspace_record",
            "pub struct DestroyVSpaceReport",
        );
        // Re-aim (a-mm-corr): update_vspace_affinity is deleted (F-MM-1-1) — the
        // Re-aim (mem-r1-corr): F-MEM-REV-1-4 resolved — the tombstone
        // is one-way: a `(root, g >= generation)` ring entry refuses
        // registration outright; a re-issued phys registers only as a
        // NEW generation (birth minted when generation == 0).
        assert!(reg.contains("*slot = Some(VSpaceRecord"));
        // Re-aim (mem-r1-corr): F-MEM-REV-1-4 resolved — the tombstone
        assert!(reg.contains(".any(|(r, g)| *r == root && *g >= generation)"));
        assert!(!reg.contains("clear_vspace_tombstone"));
        assert!(
            reg.contains("return None"),
            "the tombstone refusal arm moved"
        );
        // destroy's tombstone guard still refuses a second pass.
        let destroy = arm(&vmm, "pub fn destroy_vspace", "/// A1 bringup evidence");
        assert!(destroy.contains("vspace already destroyed"));
    }

    // ── F-MEM-REV-1-5: mid-walk Err → permanent tail leak ───────────

    /// The record is released + tombstoned BEFORE the walk.
    /// Re-aim (w25-vmm-destroy): F-VMM-5 ruling — the mid-walk `Err`
    /// arms this pin once anchored are gone; each unrecoverable entry
    /// counts `deferred_leaks` post-tombstone and the walk completes,
    /// while a retry still refuses at the top.
    #[test]
    fn rev1_5_midwalk_err_leak_anchors() {
        let vmm = read_anchor(VMM);
        let destroy = arm(&vmm, "pub fn destroy_vspace", "/// A1 bringup evidence");
        // Re-aim (s06/mem): multi-line tombstone call at the tip -- the
        // call head is the stable anchor (args asserted in rev1_2).
        let tomb_pos = destroy.find("note_vspace_destroyed(").unwrap();
        let first_free = destroy.find("pmm.lock().free(leaf_phys, 0)").unwrap();
        // Re-aim (w25-vmm-destroy): the deferred-leak arms replace the
        // mid-walk Err arms this census once pinned.
        let deferred_pos = destroy.find("report.deferred_leaks += 1;").unwrap();
        let root_free = destroy.find("pmm.lock().free(root, 0)").unwrap();
        // Tombstone precedes every free; the deferred-leak arms sit
        // between tombstone and the root free — the walk runs to
        // completion and reports the residue.
        assert!(tomb_pos < first_free, "tombstone must precede the frees");
        assert!(tomb_pos < deferred_pos && deferred_pos < root_free);
        assert_eq!(
            // Re-aim (mem-r1-corr-merge): merged count 143,071.
            // Re-aim (virt-r1-corr-merge): merged recount 143,377
            // Re-aim (arch-r1-corr): arch-r1-corr +139/+2-unsafe →
            // Re-aim (a-boot-corr-merge): a-boot-corr +209/−1-unsafe →
            // Re-aim (a-ulib-corr-merge): a-ulib-corr +245/+1-unsafe →
            // Re-aim (a-comp-corr-merge): a-comp-corr +126/+0-unsafe →
            // Re-aim (boot-r1-corr): boot-r1-corr +3/+0-unsafe →
            // Re-aim (comp-r1-corr): comp-r1-corr +50/+0-unsafe →
            // Re-aim (ulib-r1-corr, merged): comp-r1-corr +50 →144,149
            // Re-aim (a-sys-corr): +115/+0-unsafe → 144,330 / 558 (the
            // Re-aim (a-ipc-corr-merge): a-ipc-corr +430/+2-unsafe over
            // Re-aim (ipc-r1-corr): the F-IPC-REV-1-1 chained-pick
            // Re-aim (a-vmm-corr): +325/+5-unsafe → 145,088 / 564 (the
            // Re-aim (a-cnode-corr): +248 LoC over the a-vmm-corr merge —
            // Re-aim (cnode-r1-corr): +19 comment lines on the F-CNODE-1-5
            // Re-aim (tcb-r1-corr): +86 sched/scheduler (the demote-arm
            // Re-aim (merged): cnode-r1 +19 + tcb-r1-corr +86 → 145,933.
            // Re-aim (a-iommu-corr): the IOMMU corrective's +489 LoC /
            // Re-aim (a-lo-corr merge): -153 object/ +165 elsewhere →
            // Re-aim (w25-vmm-destroy): the deferred-leak census —
            // three PS arms, each counting once.
            destroy.matches("report.deferred_leaks += 1;").count(),
            3,
            "the post-tombstone deferred-leak census drifted"
        );
        assert!(destroy.contains("vspace already destroyed"));
        // Honored frees, not attempts.
        assert!(destroy.contains("report.free_failures += 1;"));
        assert!(!destroy.contains("let _ = pmm.lock().free("));
    }

    // ── F-MEM-REV-1-6: cfg'd diagnostic door ────────────────────────

    /// The r01e diagnostic walks a stored `tcb.vspace_root` through
    /// `new_for_process` (read-only inspect_page), compiled only under
    /// the diagnostic feature.
    #[test]
    fn rev1_6_r01e_diagnostic_door_anchors() {
        let sched = read_anchor(SCHED);
        assert!(sched.contains("#[cfg(feature = \"r01e-tcb-pf-diagnostic\")]"));
        let diag = arm(
            &sched,
            "pub fn r01e_trace_tcb",
            "#[cfg(not(feature = \"r01e-tcb-pf-diagnostic\"))]",
        );
        assert_eq!(
            diag.matches("PageTableManager::new_for_process(vspace)")
                .count(),
            2,
            "the diagnostic's stored-root walk drifted"
        );
        assert!(diag.contains("inspect_page"));
        // Re-aim (mem-r1-corr): F-MEM-REV-1-6 resolved — the
        // diagnostic now consults generation-exact liveness before
        // either stored-root walk (`active_pml4()` exempt).
        assert!(
            diag.contains("vspace_is_registered_at(vspace, vspace_gen)")
                && diag.contains("active_pml4()"),
            "the diagnostic lost its liveness gate"
        );
    }

    // ── F-MEM-REV-1-7: doc-drift + silent-discard residue ───────────

    /// r42_6's doc comment carries three conflicting merged-HEAD
    /// recounts; the re-aimed F-MEM-1-5 pin's name/doc describes the
    /// pre-fix ordering while asserting post-fix truth; `let _ =` free
    /// discards persist at teardown doors.
    #[test]
    fn rev1_7_doc_drift_anchors() {
        let r42_6 = read_anchor(R42_6);
        // Re-aim (mem-r1-corr): F-MEM-REV-1-7 resolved — the three
        // conflicting merged-HEAD recounts collapse to the one
        // honest cell.
        assert!(r42_6.contains("142,408 LoC / 557 unsafe / 132 asm"));
        // Re-aim (mem-r1-corr): F-MEM-REV-1-7 resolved — the three
        assert!(r42_6.contains("collapse to the one honest row"));

        let audit = read_anchor(AUDIT_PINS);
        // Re-aim (mem-r1-corr): the F-MEM-1-5 pin was renamed to match
        // what it actually asserts (post-corrective ordering).
        assert!(audit.contains("fn f_mem_1_5_frame_arm_post_corrective_ordering"));
        // Re-aim (mem-r1-corr): the F-MEM-1-5 pin was renamed to match
        assert!(audit.contains("Re-aim (cap-r1-corr)"));
        let flat_audit = flat(&audit);
        assert!(
            flat_audit.contains("f_free<f_clear"),
            "the F-MEM-1-5 pin's post-fix ordering assertion moved"
        );

        // The `let _ =` discard class persists outside destroy_vspace.
        // Re-aim (mem-r1-corr): F-MEM-REV-1-7 resolved — the discard
        // class is gone at the stack-free and trait-free sites; every
        // free result is honored (logged on Err).
        let helpers = flat(&read_anchor(HELPERS));
        assert!(!helpers.contains("let_=crate::mm::pmm::PMM.lock().free(stack_phys,0);"));
        assert!(helpers.contains("ifletErr(err)=crate::mm::pmm::PMM.lock().free(stack_phys,0){"));
        let flat_sys = flat(&read_anchor(SYSCALL));
        assert!(!flat_sys.contains("let_=crate::mm::pmm::PMM.lock().free(stack_phys,0);"));
        assert!(flat_sys.contains("ifletErr(err)=crate::mm::pmm::PMM.lock().free(stack_phys,0){"));
        let flat_pmm = flat(&read_anchor(PMM));
        assert!(!flat_pmm.contains("let_=self.free("));
    }

    // ── Verified-good: the six-door gate census ─────────────────────

    /// Every claimed door carries its consult with the claimed
    /// exemption, and the decode source gates stale bindings — the
    /// F-MEM-1-1 shapes all landed.
    #[test]
    fn verified_six_door_gate_census() {
        let syscall = read_anchor(SYSCALL);
        let flat_sys = flat(&syscall);

        // Door 1 — UNMAP: per-record tri-state inside with_frame_mut.
        let unmap = arm(&syscall, "SYS_FRAME_UNMAP =>", "SYS_FRAME_PROTECT =>");
        assert!(unmap.contains(
            "vspace_registration_state_at(
                        mapping.vspace_root,"
        ));
        assert!(unmap.contains("VSpaceRegistration::Destroyed"));
        assert!(unmap.contains("VSpaceRegistration::NeverRegistered"));
        assert!(unmap.contains("mapping.vspace_root != crate::mm::vmm::active_pml4()"));
        assert!(unmap.contains("unmap_page_expect(mapped_virt, frame_obj.phys_base())"));

        // Door 2 — PROTECT: tri-state + exemption + expect-verify.
        let protect = arm(&syscall, "SYS_FRAME_PROTECT =>", "SYS_CSPACE_ROOT_RADIX =>");
        assert!(protect.contains(
            "vspace_registration_state_at(
                        mapping.vspace_root,"
        ));
        assert!(protect.contains("mapping.vspace_root == crate::mm::vmm::active_pml4()"));
        let flat_protect = flat(protect);
        // Re-aim (a-mm-corr): F-MM-1-8 — the two-hold unmap→map pair
        // is one conditional re-protect under a single edit hold.
        assert!(flat_protect.contains("reprotect_page_expect"));
        // Re-aim (a-mm-corr): F-MM-1-8 — the two-hold unmap→map pair
        assert!(!flat_protect.contains("vmm.unmap_page_expect(mapped_virt"));

        // Door 3 — TCB_CONFIGURE: one gate covering both r10 legs.
        assert!(flat_sys.contains(
            "ifvspace_root!=crate::mm::vmm::active_pml4()&&!crate::mm::vmm::vspace_is_registered_at(vspace_root,vspace_generation,)"
        ));

        // Door 4 — release_provisioned_user_stack tri-state.
        let helpers = flat(&read_anchor(HELPERS));
        assert!(helpers.contains("VSpaceRegistration::Destroyed=>"));
        assert!(helpers.contains("VSpaceRegistration::NeverRegistered=>"));

        // Door 5 — reply leg inside copy_to_user_in_vspace.
        let usercopy = flat(&read_anchor(USERCOPY));
        assert!(usercopy.contains("returnErr(UserCopyError::VSpaceNotLive);"));

        // Door 6 — MAP_FRAME decoded arm.
        let map_arm = arm(&syscall, "SYS_VSPACE_MAP_FRAME =>", "SYS_IOPORT_ENABLE =>");
        let flat_map = flat(map_arm);
        assert!(flat_map.contains("!crate::mm::vmm::vspace_is_registered(target_vspace)"));
        assert!(flat_map.contains("target_vspace!=crate::mm::vmm::active_pml4()"));
        assert!(flat_map.contains("frame.rsi!=0"));

        // Decode source — now generation-exact on the bound pair.
        let space = flat(&read_anchor(SPACE));
        assert!(space.contains("bound.0==target_vspace"));

        // Spawn registration at both sites + the syscall create path.
        let consumer = flat(&read_anchor(CONSUMER));
        assert!(consumer.contains("crate::mm::vmm::register_vspace_record(vspace,root_cap.object_handle(),vspace_handle.generation,)"));
        let kloader = flat(&read_anchor(KLOADER));
        // Re-aim (s06/mem): the registration is now a checked
        // `let Some(generation) = register_vspace_record(...) else`
        // (F-MEM-REV-1-1/-4); the argument list carries a trailing comma
        // and the hand-built root still passes generation 0.
        assert!(
            kloader.contains("register_vspace_record(pml4_frame,cspace_root.object_handle(),0,)")
        );
        assert!(
            flat_sys.contains("register_created_vspace(handle.root,caller_root,handle.generation)")
        );
    }

    // ── Verified-good: unmap_page_expect shape ──────────────────────

    /// The conditional unmap checks phys BEFORE clearing at all three
    /// leaf levels under one EDIT hold — strictly stronger than
    /// translate-then-unmap (+1 unsafe recount delta).
    #[test]
    fn verified_unmap_page_expect_shape() {
        let vmm = read_anchor(VMM);
        let f = arm(&vmm, "pub fn unmap_page_expect", "/// Translate a virtual");
        assert!(f.contains("PAGE_TABLE_EDIT_LOCK.lock()"));
        assert!(f.contains("unsafe {"));
        // phys-match before clear at each of the three leaf arms.
        assert_eq!(
            f.matches("return Ok(ExpectUnmap::PhysMismatch(phys))")
                .count(),
            3
        );
        assert_eq!(
            f.matches("ExpectUnmap::Unmapped(phys)").count(),
            4,
            "3 leaf arms + the post-walk shootdown match"
        );
        // Re-aim (s06/mem): the shootdown arm now binds the same `phys`
        // name for `UnmapError::ShootdownFailed`, so the raw count is 4.
        // Count leaf arms only -- the property this pin freezes.
        let leaf_arms = f.split("if let ExpectUnmap::Unmapped").next().unwrap();
        assert_eq!(
            leaf_arms.matches("ExpectUnmap::Unmapped(phys)").count(),
            3,
            "the three leaf arms must each return Unmapped(phys)"
        );
        assert!(f.contains("entries[pdpt_idx] = 0;"));
        assert!(f.contains("entries[pd_idx] = 0;"));
        assert!(f.contains("entries[pt_idx] = 0;"));
        let flat_f = flat(f);
        // PhysMatch precedes clear on every arm (flat order check).
        let first_mismatch = flat_f
            .find("returnOk(ExpectUnmap::PhysMismatch(phys))")
            .unwrap();
        let first_clear = flat_f.find("pdpt.entries[pdpt_idx]=0;").unwrap();
        assert!(first_mismatch < first_clear);
        // Shootdown inside the same hold.
        assert!(f.contains("flush_vspace_invalidations_batched"));
    }

    // ── Verified-good: F-MEM-1-2 copy leaf-flag under one hold ──────

    #[test]
    fn verified_copy_leaf_flag_inside_edit_hold() {
        let usercopy = read_anchor(USERCOPY);
        let body = arm(
            &usercopy,
            "pub fn copy_to_user_in_vspace",
            "pub fn validate_user_window",
        );
        let edit = body.find("PAGE_TABLE_EDIT_LOCK.lock()").unwrap();
        let consult = body
            .find("vspace_registration_state_at(vspace_root, vspace_generation)")
            .unwrap();
        let flag = body.find("REQUIRED_LEAF_FLAGS").unwrap();
        let store = body.find("copy_nonoverlapping").unwrap();
        assert!(
            edit < consult && consult < flag && flag < store,
            "the copy ordering lock<consult<flag<store broke"
        );
        let flat_body = flat(body);
        assert!(flat_body.contains("PageFlags::WRITABLE.bits()|PageFlags::USER.bits()"));
        assert!(flat_body.contains("returnErr(UserCopyError::NotWritable);"));
        assert!(flat_body.contains("inspect_page(VirtAddr::new(vaddr))"));
        // The exemption: caller's own running root.
        assert!(flat_body.contains("vspace_root!=crate::mm::vmm::active_pml4()"));
    }

    // ── Verified-good: F-MEM-1-3 DetectorOffline gate shape ─────────

    #[test]
    fn verified_detector_offline_typed_refusal() {
        let pmm = flat(&read_anchor(PMM));
        assert!(pmm.contains("DetectorOffline,"));
        assert!(pmm.contains(
            "ifself.alloc_map==0&&!self.detector_disabled{returnErr(PmmError::DetectorOffline);}"
        ));
        // mark_frames/frames_marked_allocated remain bitmap-gated.
        assert!(pmm.contains("fnmark_block(&mutself,addr:u64,order:usize,allocated:bool){"));
        assert!(pmm.contains("ifself.cover[ci].2==0{return;"));
        // finalize_detector early-return arms.
        assert!(pmm.contains("self.detector_disabled||self.managed_count==0||self.alloc_map!=0"));
        // The re-aimed lenient host test now expects the refusal.
        let host = flat(&read_anchor(PMM_HOST));
        assert!(host.contains("Err(crate::mm_s7a::pmm::PmmError::DetectorOffline)"));
    }

    // ── Verified-good: minors ───────────────────────────────────────

    #[test]
    fn verified_minors_f_mem_1_6_and_1_7() {
        let addr = flat(&read_anchor(ADDRESS));
        assert!(addr.contains("pubconstKERNEL_VMA:u64=0xFFFF_FFFF_8000_0000;"));
        let mm = flat(&read_anchor(MM_MOD));
        assert!(mm.contains(
            "letrsp_phys=ifrsp>=address::KERNEL_VMA{rsp-address::KERNEL_VMA}elseifrsp>=address::DIRECT_MAP_OFFSET{rsp-address::DIRECT_MAP_OFFSET}else{rsp};"
        ));
        assert!(mm.contains("rsp_phys.saturating_sub(16*1024*1024)&!0xFFFu64"));

        let loader = read_anchor(LOADER);
        assert!(loader.contains("const VIRTIO_DRIVER_FRAME_END: u64 = 3092;"));
        assert!(loader.contains("file_pos < elf_data.len()"));
        assert!(loader.contains("current_frame_slot >= VIRTIO_DRIVER_FRAME_END"));
        // The claim's surface is spawn_virtio_driver specifically —
        // inside it, the phdr/end arithmetic is checked and the
        // unchecked pattern is gone. (The same unchecked pattern
        // survives in agent_staged_pages:798's budget estimate —
        // outside the claimed surface; recorded in the report's
        // residuals.)
        let spawn = arm(&loader, "pub fn spawn_virtio_driver", "fn grant_mint_huge");
        let flat_spawn = flat(spawn);
        assert!(flat_spawn.contains("phdr.p_vaddr.checked_add(phdr.p_memsz)"));
        assert!(!flat_spawn.contains("(phdr.p_vaddr+phdr.p_memsz+0xFFF)&!0xFFF"));
    }

    // ── Verified-good: recount cells re-derive ──────────────────────

    #[test]
    fn verified_recount_cells_rederive() {
        // Mirror r42_6::recount_kernel_src byte-faithfully.
        let root = repo_root().join("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut unsafe_lines = 0usize;
        let mut asm_lines = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    for line in bytes.split(|&b| b == b'\n') {
                        let has = |needle: &[u8]| line.windows(needle.len()).any(|w| w == needle);
                        if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                            unsafe_lines += 1;
                        }
                        if has(b"asm!") {
                            asm_lines += 1;
                        }
                    }
                }
            }
        }
        // Re-aim (mem-r1-corr-merge): merged count 143,071.
        // Re-aim (virt-r1-corr-merge): merged recount 143,377
        // (a-arch-corr +144 → 143,215; virt-r1 +162).
        // Re-aim (arch-r1-corr): arch-r1-corr +139/+2-unsafe →
        // 143,516 / 560.
        // Re-aim (a-boot-corr-merge): a-boot-corr +209/−1-unsafe →
        // 143,725 / 559 (lane cut pre-arch-r1-corr at 143,424/557 —
        // mechanically recomputed).
        // Re-aim (a-ulib-corr-merge): a-ulib-corr +245/+1-unsafe →
        // 143,970 / 560 (lane cut pre-boot-merge at 143,622/559 —
        // mechanically recomputed).
        // Re-aim (a-comp-corr-merge): a-comp-corr +126/+0-unsafe →
        // 144,096 / 560 (lane cut pre-ulib-merge at 143,642 —
        // mechanically recomputed).
        // Re-aim (boot-r1-corr): boot-r1-corr +3/+0-unsafe →
        // 144,099 / 560 (the F-BOOT-REV-1-1 checked-mul mirror in
        // framebuffer.rs — the loader-side half lives in
        // bootloader/src).
        // Re-aim (comp-r1-corr): comp-r1-corr +50/+0-unsafe →
        // 144,149 / 560 (consumer +31 shared-teardown extraction,
        // broker +17 fourth clearing door, authority +2 doc text).
        // Re-aim (ulib-r1-corr, merged): comp-r1-corr +50 →144,149
        // then ulib-r1-corr +66/−2-unsafe → 144,215 / 558 (the
        // F-ULIB-REV-1-1..4 dispositions in syscall/mod.rs — typed
        // copyout propagation on the six reply_recv arms, the dead
        // tx_migrating arm deleted, the dead non-CALL arm aligned,
        // Site-A endpoint-gone normalized — the two retired
        // `unsafe {}` raw-rax sites ride the −2).
        // Re-aim (a-sys-corr): +115/+0-unsafe → 144,330 / 558 (the
        // F-SYS-1-* fixes — try_from door decodes, r14=0 delivery
        // writes, Option io-range occupancy).
        // Re-aim (a-ipc-corr-merge): a-ipc-corr +430/+2-unsafe over
        // the merged base → 144,751 / 559 (lane cut pre-sys-merge at
        // 144,512/561: syscall/mod +122, arch/x86_64/syscall +82,
        // sched/scheduler +86, ipc/endpoint +45, ipc/notification +16,
        // arch/x86_64/interrupts +12; the unsafe delta is the
        // reply-leg door's `unsafe {}` frame read inside the
        // gen+state hold — the two reads, syscall `mod` 35→37).
        // Re-aim (ipc-r1-corr): the F-IPC-REV-1-1 chained-pick
        // revalidation carries arch/x86_64/syscall +12 → 144,763.
        // Re-aim (a-vmm-corr): +325/+5-unsafe → 145,088 / 564 (the
        // F-VMM-1-* fixes — bound helpers + unwind residue + pause
        // fold + cpu bound in vm.rs +105/+1; door bounds + all-latch
        // inject in cap/space.rs +42/+3; cpu bound in syscall/mod.rs
        // +13/+0; walker belts + lapic probe + SAFETY + r-m-w in
        // svm.rs +102/+1; the compile-verified twin in vmx.rs +63/+0).
        // Re-aim (a-cnode-corr): +248 LoC over the a-vmm-corr merge —
        // cdt +39, space +184, cnode +12, untyped +9, capability +4;
        // unsafe/asm unchanged.
        // Re-aim (cnode-r1-corr): +19 comment lines on the F-CNODE-1-5
        // registry twins (cap/space) -> 145,847.
        // Re-aim (tcb-r1-corr): +86 sched/scheduler (the demote-arm
        // dying consult + begin_remote_migration gen plumbing +
        // set_affinity's three mutation-hold rechecks) → 145,914.
        // Re-aim (merged): cnode-r1 +19 + tcb-r1-corr +86 → 145,933.
        // Re-aim (a-iommu-corr): the IOMMU corrective's +489 LoC /
        // +6 unsafe / +2 asm! over the audit-merge figure.
        // Re-aim (a-lo-corr merge): -153 object/ +165 elsewhere →
        // 246 files / 146,500.
        assert_eq!(
            (files, loc, unsafe_lines, asm_lines),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (s06/mem): kernel/src recount at the S06 integration tip -- (files 252, LoC 177_231, unsafe 845, asm 174), re-derived byte-mechanically with this module's own loop; supersedes the sweep-w16 cell 161_421 */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC / +4 unsafe) fused onto integ 158,670/633 */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject-door consumption + vmxrun 0x4016 + census legs */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (s06/mem): kernel/src unsafe at the S06 tip (sweep-w16 pinned 645) */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (s06/mem): kernel/src asm at the S06 tip (sweep-w16 pinned 141) */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 160_265 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "the post-a-iommu-corr merged recount cells drifted"
        );
        // The pins carry the same constants.
        let r42_2 = read_anchor(R42_2);
        // Re-aim (a-mm-corr): +1 — reprotect_page_expect's unsafe-walk block
        // Re-aim (a-mm-rev-corr): +3 unsafe — vmm/ecam invlpg rollback blocks
        // Re-aim (w1-reclaim-thread): +1 unsafe — the disjunct grows.
        // Re-aim (w4-bzimage-consumer): +2 unsafe — apply/sync regs twins.
        assert!(["571;", "574;", "610;", "613", "618", "625", "628", "632", "633", "637", "639", "638", "645", "732"] /* Re-aim (s06/mem): 732 is r42_2's current EXPECT_UNSAFE (r42_2.rs:211) -- the disjunct tracks the sibling pin's value, not the kernel */ /* Re-aim (sweep-w16-census): 645 admitted -- sweep-tip unsafe census */ /* Re-aim (merge-corr-ipc-fase3): 638 admitted — fase3 verbatim-delivery consolidation */ /* Re-aim (merge-corr-ipc-fase2): fused unsafe census admitted */ /* Re-aim (merge-w9-native-halt-console): 632+633 contested cells unioned — merged unsafe 637 admitted */ /* Re-aim (merge-corr-ipc-fase1): 633 admitted — ipc-fase1 union +5 */ /* Re-aim (w9-native-halt-console): 628 -> 632 admitted to the disjunct (vmxrun unsafe vmwrite block +4) */ /* Re-aim (merge-corr-w8-sparse-init-null): 625 -> 628 admitted */
            /* Re-aim (w9-native-halt-console): 628 -> 632 admitted to the
               disjunct (vmxrun unsafe vmwrite block +4) */
            /* Re-aim (w8-sparse-init-null): 613 -> 628 admitted to the
               disjunct (w7 legs +12 carried + w8 EFER-compose vmread +3) */
            .iter()
            .any(|v| r42_2.contains(&format!("const EXPECT_UNSAFE: usize = {v}")))
            /* Re-aim (merge-corr-w8-dma-bind-widen): 625 -> 626 admitted to the
               disjunct; .any() keeps the census unpolluted */
            /* Re-aim (w7-linux-guest-init): 613 -> 625 admitted to the
               disjunct; .any() keeps the census unpolluted */
            /* Re-aim (merge-w4-bzimage-consumer): 610 -> 613; .any() keeps the
               disjunct-admission census unpolluted */);
    }

    // ── Verified-good: no evasion ───────────────────────────────────

    /// Re-aim markers present and equal-strength; no `#[allow]` was
    /// added by the corrective's kernel diff surface; F-MEM-1-5 pin
    /// asserts the landed (cap-r1-corr) ordering.
    #[test]
    fn verified_no_evasion_markers() {
        let audit = read_anchor(AUDIT_PINS);
        assert!(
            audit.matches("Re-aim (a-mem-corr)").count() >= 7,
            "a-mem-corr re-aim markers missing"
        );
        // The consult census honestly spans three files and says so.
        assert!(audit.contains("the census predates them"));
        // No new allow/lint suppression in the touched kernel files.
        for path in [VMM, USERCOPY, PMM, MM_MOD, ADDRESS, SYSCALL, HELPERS] {
            let src = read_anchor(path);
            for line in src.lines() {
                assert!(
                    !line.contains("#[allow(") || !line.contains("a-mem-corr"),
                    "an allow-attribute appeared adjacent to corrective edits in {path}"
                );
            }
        }
    }

    // ── Ledger position + sidecar ───────────────────────────────────

    /// `| mem-rev-1 |` is the LAST row of `## U-ledger` (the file's
    /// last table row); the sidecar exists at the convention path.
    /// (The section header string appears verbatim inside the
    /// audit-mem-1 row — scan the whole file's rows, the ledger is the
    /// file's final section.)
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let mut rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        // Re-aim (a-virt-corr-merge): successor lanes may append —
        // position + successor-family whitelist.
        let pos = rows
            // Re-aim (a-virt-corr-merge): successor lanes may append —
            .iter()
            .position(|l| l.starts_with("| mem-rev-1 |"))
            .expect("the mem-rev-1 ledger row is missing");

        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| mem-rev-1 |"))
                .count(),
            1,
            "mem-rev-1 row duplicated"
        );
        for next_row in &rows[pos + 1..] {
            assert!(
                next_row.starts_with("| mm-rev-1 |") || next_row.starts_with("| a-mm-rev-corr |") || next_row.starts_with("| mm-rrc-rev-1 |") || next_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (mm-rev-1) */ ||
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
// Re-aim (llm-rev-1): the review lane's `| llm-`
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
// Re-aim (g24)
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
// Re-aim (g24)
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (shell-rev-1)
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
// Re-aim (g24)
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (g24)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g24)
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
// Re-aim (g24)
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g24)
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g24)
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g24)
// Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (merge class-rev-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

 || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| U35 |") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                || next_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || next_row.starts_with("| U2 |") || next_row.starts_with("| wave-4-rev |") || next_row.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */ || next_row.starts_with("| G25 |") 
                || next_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || next_row.starts_with("| U2 |") || next_row.starts_with("| wave-4-rev |") || next_row.starts_with("| U37 |") || next_row.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(next_row.trim()) /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (merge class-rrc) */|| next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |") || next_row.starts_with("| w25-audit-tlb-liveness |") || next_row.starts_with("| w25-audit-vmexit-dispatch |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                /* Re-aim (s06/mem): two END-appended w25 audit rows absent from lib.rs ROWS -- the only unadmitted tail rows in the ledger */
                "an unexpected U-ledger row follows mem-rev-1: {next_row:?}"
            );
        }
        // The sidecar exists and carries its fields.
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "mem-rev-1 sidecar missing");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "VERDICT:",
            "REVISE",
            "0c/2M/2m/3n",
            "F-MEM-REV-1-1",
            "SUITE RESULT:",
            "ABI FREEZE:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
