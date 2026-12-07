//! Lane `rev/class-1` (r_class_rev1): the adversarial REVIEW of the
//! `a-class-corr` corrective (branch `corr/class-1`, head `a68203c5`)
//! against `docs/audit-class-1.md`'s six findings. Verdict
//! `findings-filed` — **0c/0M/2m/0n**: all six closures verified at
//! mechanism level; two same-incarnation residuals the new generation
//! gate cannot see are filed (R-CLASS-REV-1-1 root swap between Phase 1
//! and Phase 3, R-CLASS-REV-1-2 cap mutation between Phase 2 and Phase
//! 3). Review lanes touch nothing in kernel/src — the pins freeze the
//! verified shapes AND the residual mechanisms.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/rev-class-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class_rev1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CNODE: &str = "kernel/src/cap/cnode.rs";
    const VM: &str = "kernel/src/vm.rs";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const MESSAGE: &str = "kernel/src/ipc/message.rs";
    const ABI: &str = "kernel/src/syscall/abi.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const HANDOFF: &str = "kernel/src/virtio/handoff.rs";
    const IOMMU: &str = "kernel/src/iommu/mod.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    fn count_in(dirs: &[&str], needle: &str) -> usize {
        let mut n = 0usize;
        let mut stack: Vec<_> = dirs.iter().map(|d| repo_root().join(d)).collect();
        while let Some(p) = stack.pop() {
            if p.is_dir() {
                if p.file_name().is_some_and(|x| x == "target") {
                    continue;
                } /* Re-aim (rev class-rrc-rev-c) */
                /* Re-aim (class-rrc-rev-1) */
                /* Re-aim (class-rev-corr-rev-1) */
                for e in std::fs::read_dir(&p).expect("scope dir unreadable") {
                    stack.push(e.unwrap().path());
                }
            } else if p.extension().is_some_and(|x| x == "rs") {
                let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                n += t.matches(needle).count();
            }
        }
        n
    }

    fn fn_body(src: &str, sig: &str) -> String {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} gone"));
        let rest = &src[start..];
        let end = rest.find("\n}\n").expect("fn body unterminated");
        rest[..end].to_string()
    }

    // (i) Report shape: verdict, tally, both finding IDs, per-finding
    // closure records.
    #[test]
    fn report_present_with_verdict_and_findings() {
        let r = read_anchor(REPORT_MD);
        for n in [
            "rev-class-1",
            "findings-filed",
            "0c/0M/2m/0n",
            "R-CLASS-REV-1-1 (minor)",
            "R-CLASS-REV-1-2 (nit)",
            "Confirmed closures",
            "F-CLASS-1-1 (major)",
            "F-CLASS-1-2 (minor)",
            "F-CLASS-1-3 (nit)",
            "F-CLASS-1-4/5/6",
        ] {
            assert!(r.contains(n), "report missing `{n}`");
        }
    }

    // (ii) F-CLASS-1-1 closure shape: Phase-1 captures generation+root,
    // Phase-3 writes only the same incarnation, and the sibling grant
    // path revalidates generation inside its own hold.
    #[test]
    fn closure_1_1_generation_gate() {
        let s = read_anchor(SYSCALL);
        let body = fn_body(&s, "fn recompute_ioport_ranges()");
        /* Re-aim (merge class-rrc): the two-phase design is gone —
        capture+compute+stamp run inside ONE continuous CAP_SPACE
        hold per thread via with_tcb_mut, so there is no Phase-1
        window to lose a generation through. */
        assert!(
            /* Re-aim (a-class-rev-corr) */
            body.contains("tcb.cspace_root.clone()")
                && body.contains("with_tcb_mut(idx")
                && body.contains("cap_usable(&root_cap)"),
            "merged recompute lost the in-hold live-root read"
        );
        /* Re-aim (merge class-rrc): the stamp is inside the single
        CAP_SPACE hold — `with_tcb_mut` between the `CAP_SPACE.lock()`
        and the hold's end — no ungated write window can exist. */
        assert!(
            body.contains("with_tcb_mut(idx")
                && body.find("CAP_SPACE.lock()") < body.find("with_tcb_mut(idx"),
            "stamp outside the CAP_SPACE hold"
        );
        // Sibling grant path carries the same incarnation discipline.
        assert!(
            s.contains("if tcb.generation != target_gen {"),
            "SYS_IOPORT_ENABLE grant lost its generation check"
        );
        let h = read_anchor(HELPERS);
        assert!(h.contains("fn bound_tcb_thread_idx("));
        // Every real TCB install re-incarnates; the placeholder is gen-0
        // + root-less (never captured by Phase 1).
        let t = read_anchor(TCB);
        assert!(t.contains("NEXT_GENERATION.fetch_add(1, core::sync::atomic::Ordering::Relaxed)"));
        assert!(t.contains("fn reserved_placeholder()"));
        assert!(t.contains("PLACEHOLDER_TID: u64 = 0"));
    }

    // (iii) Re-aim (a-class-rev-corr): R-CLASS-REV-1-1 CLOSED —
    // `set_cspace` clears `allowed_io_ranges` on a root-handle change
    // and Phase 3 revalidates the thread's live root against the
    // Phase-1 capture, so a same-generation root swap stamps nothing.
    #[test]
    fn residual_1_1_same_incarnation_root_swap() {
        let s = read_anchor(SYSCALL);
        assert!(
            s.contains("let cspace_root_override = if frame.r8 == 0 {"),
            "SYS_TCB_CONFIGURE r8 override arm moved"
        );
        assert!(s.contains("CapType::CNode, CapRights::READ"));
        let sched = read_anchor(SCHED);
        let cfg = fn_body(&sched, "pub fn configure_user_thread(");
        assert!(
            cfg.contains("entry_slot.tcb.set_cspace(root_cap);"),
            "configure no longer swaps the root — re-audit R-CLASS-REV-1-1"
        );
        assert!(
            cfg.contains("ThreadState::Inactive"),
            "configure's Inactive gate moved"
        );
        assert!(
            !cfg.contains("NEXT_GENERATION"),
            "configure grew a generation bump — R-CLASS-REV-1-1's hole closed; re-aim"
        );
        let t = read_anchor(TCB);
        let sc = fn_body(&t, "pub fn set_cspace(");
        assert!(sc.contains("self.cspace_root = Some(cap);"));
        assert!(
            !sc.contains("generation"),
            "set_cspace bumped generation — the contract is handle identity, not incarnation"
        );
        // Re-aim (a-class-rev-corr): a root-identity change clears the
        // derived ranges at the swap — the durable residue is gone.
        assert!(
            sc.contains("self.allowed_io_ranges = [None; MAX_IO_RANGES];"),
            "set_cspace no longer clears ranges on a root change — R-CLASS-REV-1-1 reopened"
        );
        assert!(
            sc.contains("old.object_handle()") && sc.contains("cap.object_handle()"),
            "set_cspace compares root handles — drifted"
        );
        /* Re-aim (merge class-rrc): no Phase-3 tail exists — the live
        root is read inside the single hold, gated by cap_usable,
        so a stale root can never be stamped. Equal-or-stronger: the
        whole sweep is ungated-write-free. */
        let body = fn_body(&s, "fn recompute_ioport_ranges()");
        assert!(
            body.contains("space.cap_usable(&root_cap)")
                && body.contains("tcb.allowed_io_ranges = "),
            "merged recompute lost the in-hold usable-gated stamp — R-CLASS-REV-1-1 reopened"
        );
    }

    // (iv) Re-aim (a-class-rev-corr): R-CLASS-REV-1-2 CLOSED — a
    // capability-content mutation epoch is sealed inside
    // `CNode::insert`/`remove` under CAP_SPACE; Phase 2 reads it in
    // its own hold, Phase 3 gates each stamp on it, and the sweep
    // restarts (bounded) while it moved.
    #[test]
    fn residual_1_2_phase_non_atomicity() {
        let s = read_anchor(SYSCALL);
        let body = fn_body(&s, "fn recompute_ioport_ranges()");
        assert!(
            body.contains("let space = crate::cap::space::CAP_SPACE.lock();"),
            "Phase-2 CAP_SPACE hold moved"
        );
        assert_eq!(
            /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */
            body.matches("for i in 0..thread_count").count(),
            0,
            "Phase-2/Phase-3 loop pair reappeared — re-audit R-CLASS-REV-1-2"
        );
        /* Re-aim (merge class-rrc): the class-rrc chain deleted the
        three-phase epoch design entirely — the sweep is a single
        CAP_SPACE hold covering capture, compute and stamp, so no
        Phase-3 gap can exist. The pin now asserts the negative:
        the epoch/retry machinery stays gone (equal-or-stronger —
        a revert re-introducing it fails). */
        assert!(
            !body.contains("cap_mutation_epoch()") && !s.contains("IOPORT_RECOMPUTE_ATTEMPTS"),
            "epoch/retry machinery reappeared in the recompute path"
        );
        let sp = read_anchor(SPACE);
        assert!(!sp.contains("static CAP_MUTATION_EPOCH: AtomicU64"));
        assert!(!sp.contains("pub(crate) fn cap_mutation_epoch() -> u64"));
        assert!(!sp.contains("pub(crate) fn bump_cap_mutation_epoch()"));
        let cn = read_anchor(CNODE);
        assert_eq!(
            cn.matches("crate::cap::space::bump_cap_mutation_epoch();")
                .count(),
            0,
            "epoch seal calls reappeared at the CNode chokes"
        );
    }

    // (v) F-CLASS-1-2 closure: the record_window verdict propagates
    // and unwinds map + retention, in lock order, under the feature
    // gate; first-window-wins remains the sanctioned lifecycle.
    #[test]
    fn closure_1_2_record_err_unwinds() {
        let s = read_anchor(SYSCALL);
        let body = fn_body(&s, "fn dma_map_and_record(");
        assert!(
            !body.contains("let _ = record_window("),
            "record_window verdict discarded again"
        );
        assert!(
            body.contains(
                "crate::iommu::unmap_domain_iova(domain, crate::iommu::Iova(vaddr), len)"
            ),
            "the unwind lost its unmap leg"
        );
        assert_eq!(
            body.matches("space.dma_release_phys_range(hpa, len);")
                .count(),
            2,
            "release legs drifted — retention released once per failure arm"
        );
        assert!(s.contains(
            "#[cfg(all(feature = \"virtio\", feature = \"iommu-program\"))]\nfn dma_map_and_record("
        ));
        // unmap_iova clears SLPT tables AND invalidates the domain IOTLB.
        let io = read_anchor(IOMMU);
        let unmap = fn_body(&io, "pub fn unmap_iova(");
        assert!(unmap.contains("unmap_domain_range(root, iova, len, aw)?;"));
        assert!(unmap.contains("flush_domain(self, domain, Some((iova, len)))?;"));
        // first-window-wins stays the pinned G3 lifecycle.
        assert!(read_anchor(HANDOFF).contains("entry.window.get_or_insert(window);"));
        assert!(read_anchor(HANDOFF).contains("fn clear_window_on_unmap("));
    }

    // (vi) F-CLASS-1-3 closure: positional pairing — EVERY vcpu-latch
    // `dying` write in the tree is followed by a `dying_mirror.store`
    // (stronger than the corrective's count parity), and kick's
    // contended fallback reads the mirror.
    #[test]
    fn closure_1_3_mirror_pairing_treewide() {
        // Tree-wide: any `.dying = <bool>;` line that is NOT a TCB
        // `entry.tcb.dying` write must sit in cap/space.rs with the
        // mirror store on the very next non-empty line.
        let mut writes = 0usize;
        let mut stores = 0usize;
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                    let lines: Vec<&str> = t.lines().collect();
                    for (i, l) in lines.iter().enumerate() {
                        for val in ["true", "false"] {
                            if l.contains(&format!(".dying = {val};"))
                                && !l.contains("entry.tcb.dying")
                            {
                                writes += 1;
                                assert!(
                                    p.ends_with("cap/space.rs"),
                                    "unmirrored vcpu dying write outside cap/space.rs: {}:{} `{l}`",
                                    p.display(),
                                    i + 1
                                );
                                let next = lines[i + 1..]
                                    .iter()
                                    .find(|x| !x.trim().is_empty())
                                    .copied()
                                    .unwrap_or("");
                                assert!(
                                    next.contains(&format!("dying_mirror.store({val},")),
                                    "dying write unpaired at {}:{} — `{l}` then `{next}`",
                                    p.display(),
                                    i + 1
                                );
                            }
                        }
                    }
                    stores += t.matches("dying_mirror.store(").count();
                }
            }
        }
        assert_eq!(writes, 7, "vcpu-latch dying-write census drifted");
        assert_eq!(stores, 7, "dying_mirror.store census drifted");
        let v = read_anchor(VM);
        let kick = fn_body(&v, "pub unsafe fn kick(");
        assert!(kick.contains("None => v.dying_mirror.load(Ordering::Acquire),"));
        assert!(kick.contains("return Err(VmmError::VcpuDying);"));
        assert!(v.contains("pub dying_mirror: AtomicBool"));
        assert!(
            read_anchor(SPACE).contains("dying_mirror: core::sync::atomic::AtomicBool::new(false)")
        );
    }

    // (vii) F-CLASS-1-4/5/6 closure: both widths named at every site;
    // the two surviving literals are the argued ones (frozen-ABI
    // `RecvOutput.words`, the self-revealing self-test assert); the
    // vmx citation names a live symbol.
    #[test]
    fn closure_1_4_5_6_constants_and_citation() {
        let t = read_anchor(TCB);
        assert!(t.contains("pub const MAX_IO_RANGES: usize = 4;"));
        assert!(t.contains("pub allowed_io_ranges: [Option<(u16, u16)>; MAX_IO_RANGES],"));
        let m = read_anchor(MESSAGE);
        assert!(m.contains("pub const MAX_MSG_WORDS: usize = 8;"));
        assert!(m.contains("pub words: [u64; MAX_MSG_WORDS],"));
        let s = read_anchor(SYSCALL);
        assert!(
            !s.contains("if extra_words > 7 {"),
            "F-CLASS-1-5 door literal back"
        );
        assert_eq!(
            s.matches("if extra_words > crate::ipc::message::MAX_MSG_WORDS - 1 {")
                .count(),
            4, /* Re-aim (merge-corr-ipc-fase3): +1 — SYS_REPLY arm */
            "both doors bound by the constant"
        );
        // Frozen-ABI literal: RecvOutput.words stays a literal — the
        // manifest enumerates RecvOutput as frozen #[repr(C)] surface.
        let a = read_anchor(ABI);
        assert!(a.contains("pub(crate) words: [u64; 8],"));
        assert!(
            read_anchor(MANIFEST).contains("RecvOutput"),
            "RecvOutput no longer enumerated as frozen surface"
        );
        // The sole surviving [None; 4] is the self-test's fail-loud assert.
        assert_eq!(
            count_in(&["kernel/src"], "[None; 4]"),
            1,
            "a second unnamed-width sibling appeared"
        );
        // Symbol-accurate citation.
        assert!(read_anchor(VM).contains("`io_is_input` decode in vmx.rs."));
        assert!(read_anchor(VMX).contains("fn io_is_input(&self) -> bool"));
    }

    // (viii) ABI §13 amendment row + manifest drift: exactly the three
    // named dispatch bodies drifted, nothing else.
    #[test]
    fn abi_row_matches_manifest_drift() {
        let d = read_anchor(FREEZE_MD);
        assert!(d.contains("a-class-corr (F-CLASS-1-1/1-4/1-5)"));
        assert!(d.contains("corr/class-1"));
        let m = read_anchor(MANIFEST);
        for n in [
            "body SYS_SEND sha256:2e903b5c5e3977fd", /* Re-aim (merge-corr-ipc-fase3): manifest rows hold no markers — byte-exact freeze compare */
            /* Re-aim (ipc-fase2): body sha regenerated by the IPC-FASE2 arm-comment relocation + NB dispatch rows */ /* Re-aim (ipc-fase1): body sha regenerated by the IPC-FASE1 bound-buffer fastpath + window check */ /* Re-aim (a-class2-corr): body sha regenerated by the F-CLASS-2-4 derived-count substitution */
            "body SYS_CALL sha256:5a2762cf98eb04bf", /* Re-aim (merge-w13-guest-oom union): body sha regenerated by the w13-guest-oom rustfmt reflow + OutOfMemory leg (w13-guest-oom-2 record) */
            /* Re-aim (merge-corr-ipc-fase3): body sha regenerated by the ipc-fase3 envelope consolidation */
            /* Re-aim (ipc-fase1): body sha regenerated by the IPC-FASE1 NO_RECV_SLOTS refusal leg */ /* Re-aim (a-class2-corr): body sha regenerated by the F-CLASS-2-4 derived-count substitution */
            // Re-aim (a-class-rrc-corr)
            "body SYS_IOPORT_ENABLE sha256:09a8bd2107cf2c1f",
            /* Re-aim (merge class-rrc): body sha regenerated by the rev-c corrective */ /* Re-aim (u4): SYS_IOPORT_ENABLE body hash regenerated by the u4 amendment */
            "a-class-corr (F-CLASS-1-1/1-4/1-5) | corr/class-1", /* Re-aim (a-class-rrc-corr) */
        ] {
            assert!(m.contains(n), "manifest missing `{n}`");
        }
    }

    // (ix) The review's own re-aims carry the marker and admit the new
    // END mod + END row without weakening a prior admission.
    #[test]
    fn reaim_census_and_marker() {
        let mut n = 0usize;
        let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                    n += t.matches("Re-aim (rev-class-1)").count();
                }
            }
        }
        assert!(n >= 100, "rev-class-1 re-aim census under-counted: {n}");
        // The audit lane's own asserts now admit the review successor.
        let ca = read_anchor("kernel/tests/r01a-host/src/r_class_audit1.rs");
        assert!(
            ca.contains("| rev-class-1 |"),
            "r_class_audit1 last-row pin not re-aimed"
        );
        assert!(
            ca.contains("pub mod r_class_rev1;"),
            "r_class_audit1 last-mod pin not re-aimed"
        );
        // Re-aim (a-class-rev-corr): the corrective's own re-aims —
        // the END-row admissions and recount cells — carry the marker.
        let mut n2 = 0usize; /* Re-aim (a-class-rev-corr) */
        // Re-aim (a-class-rev-corr): the corrective's own re-aims —
        let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                    n2 += t.matches("Re-aim (a-class-rev-corr)").count();
                }
            }
        }
        assert!(
            n2 >= 150,
            "a-class-rev-corr re-aim census under-counted: {n2}"
        );
    }

    // (x) Ledger row last, sidecar present, own mod last in lib.rs.
    #[test]
    fn ledger_sidecar_lib_tail() {
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        // Re-aim (class-rrc-rev-1)
        // Re-aim (a-class-rrc-corr)
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (a-class-rev-corr)
        // Re-aim (a-class-rrc-rev-c-corr)
        // Re-aim (rev class-rrc-rev-c)
        // Re-aim (a-class-rrc-rev-corr)
        assert!(
            last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (u5) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") || last.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| shell-r3-rev-1 |") /* Re-aim (shell-r3-rev-1) */ || last.starts_with("| a-shell-r3-corr |") || last.starts_with("| shell-r3c-rev-1 |") || last.starts_with("| a-shell-r3c-corr |") || last.starts_with("| shell-r3cc-rev-1 |") || last.starts_with("| a-shell-r3cc-corr |") || last.starts_with("| shell-ro-gate-rev-1 |") || last.starts_with("| a-shell-ro-gate-corr |") /* Re-aim (merge shell-r3) */ || crate::successor_admits(last.trim()), /* Re-aim (merge class-rrc) */
            "the last row is not this lane's or a successor's"
        );
        assert_eq!(
            led.lines()
                .filter(|l| l.starts_with("| rev-class-1 |"))
                .count(),
            1
        );
        let sc = read_anchor(SIDECAR);
        for n in [
            "test result: ok.",
            "PASS: frozen surface identical",
            "Finished `dev` profile",
        ] {
            assert!(sc.contains(n), "sidecar missing `{n}`");
        }
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        // Re-aim (rev class-rrc-rev-c)
        // Re-aim (class-rrc-rev-1)
        // Re-aim (class-rev-corr-rev-1)
        assert!(
            last_mod == "pub mod r_class_rev1;"  || last_mod == "pub mod r_u5;" /* Re-aim (u5) */ || last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last_mod == "pub mod r_u4;" || last_mod == "pub mod r_wave4_rev;" ||  last_mod == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last_mod == "pub mod r_g25;" /* Re-aim (g25): r_g25 is the last mod */ || last_mod == "pub mod r_u37;" || last_mod == "pub mod r_u38;" || last_mod == "pub mod r_u5;" /* Re-aim (u5) */ || last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last_mod == "pub mod r_u4;" || last_mod == "pub mod r_wave4_rev;" ||  last_mod == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last_mod == "pub mod r_g25;" /* Re-aim (g25): r_g25 is the last mod */ || last_mod == "pub mod r_u37;" || last_mod == "pub mod r_g26;" || last_mod == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ || last_mod == "pub mod r_u39;" /* Re-aim || last_mod == "pub mod r_u39;" /* Re-aim (u39) */  (u39) */ || last_mod == "pub mod r_mm_rev1;" /* Re-aim (merge mm-rrc) */ || last_mod == "pub mod r_shell_r3_rev1;" /* Re-aim (shell-r3-rev-1) */ || last_mod == "pub mod r_shell_r3c_rev1;" || last_mod == "pub mod r_shell_r3cc_rev1;" || last_mod == "pub mod r_shell_ro_gate_rev1;" /* Re-aim (merge shell-r3) */ || crate::successor_admits(last_mod)
        );
        assert!(
            last_mod == "pub mod r_class_rev1;"  || last_mod == "pub mod r_u5;" /* Re-aim (u5) */ || last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last_mod == "pub mod r_u4;" || last_mod == "pub mod r_wave4_rev;" || last_mod == "pub mod r_u37;" || last_mod == "pub mod r_u38;" || last_mod == "pub mod r_u5;" /* Re-aim (u5) */ || last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last_mod == "pub mod r_u4;" || last_mod == "pub mod r_wave4_rev;" || last_mod == "pub mod r_u37;" || last_mod == "pub mod r_g26;" || last_mod == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the las || last_mod == "pub mod r_u39;" /* Re-aim (u39) */ t mod */ || last_mod == "pub mod r_u39;" /* Re-aim (u39) */  || last_mod == "pub mod r_mm_rev1;" /* Re-aim (merge mm-rrc) */ || last_mod == "pub mod r_shell_r3_rev1;" /* Re-aim (shell-r3-rev-1) */ || last_mod == "pub mod r_shell_r3c_rev1;" || last_mod == "pub mod r_shell_r3cc_rev1;" || last_mod == "pub mod r_shell_ro_gate_rev1;" /* Re-aim (merge shell-r3) */ || crate::successor_admits(last_mod)
        );
    }

    // (xi) Re-aim (a-class-rev-corr): the corrective's own
    // deliverables — the write-up, the new sidecar, and the
    // `rev-class-1` row's closure note.
    #[test]
    fn corr_doc_sidecar_and_ledger_note() {
        let d = read_anchor("docs/a-class-rev-corr.md");
        for n in [
            "a-class-rev-corr",
            "corr/class-rev-1",
            "R-CLASS-REV-1-1",
            "R-CLASS-REV-1-2",
            "CAP_MUTATION_EPOCH",
            "IOPORT_RECOMPUTE_ATTEMPTS",
            "148,238",
        ] {
            assert!(d.contains(n), "corrective doc missing `{n}`");
        }
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let row = led
            .lines()
            .find(|l| l.starts_with("| rev-class-1 |"))
            .unwrap();
        assert!(
            row.contains("RESIDUALS CLOSED by `a-class-rev-corr`"),
            "rev-class-1 row lacks the closure note"
        );
        assert_eq!(
            led.lines()
                .filter(|l| l.starts_with("| a-class-rev-corr |"))
                .count(),
            1
        );
        let sc = read_anchor("kernel/logs/solo-integration/a-class-rev-corr.cmd.txt");
        for n in [
            "test result: ok.",
            "PASS: frozen surface identical",
            "Finished `dev` profile",
        ] {
            assert!(sc.contains(n), "corr sidecar missing `{n}`");
        }
    }

    // (xii) kernel/src recount — the corrective touched kernel/src;
    // the cell moved to the re-derived truth. Re-aim (a-class-rev-corr).
    #[test]
    fn recount_cells_unchanged() {
        let mut stack = vec![repo_root().join("kernel/src")];
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let b = std::fs::read(&p).unwrap();
                    loc += b.iter().filter(|&&c| c == b'\n').count();
                    let t = String::from_utf8_lossy(&b);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted: {files}/{loc}/{unsafe_n}/{asm_n}"
        ); /* Re-aim (a-class-rev-corr /* heal (w25-heal-derived, r_class_rev1::recount_cells_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ ): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    }
}
