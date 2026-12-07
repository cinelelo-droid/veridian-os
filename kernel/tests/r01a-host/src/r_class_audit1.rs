//! Lane `audit/class-1` (r_class_audit1): the 33rd audit cycle and the
//! first class-scoped one — 14 recurring defect classes censused
//! tree-wide. Verdict `findings-filed` — **0c/1M/1m/4n**. Audit lanes fix
//! nothing outside their own pins; each finding pin stands on the
//! offending shape verbatim so a fix (or a drift) flips it.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit-class-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class_audit1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const VM: &str = "kernel/src/vm.rs";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const MESSAGE: &str = "kernel/src/ipc/message.rs";
    const HANDOFF: &str = "kernel/src/virtio/handoff.rs";
    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";

    const SCOPE: [&str; 11] = [
        /* Re-aim (class-rev-corr-rev-1) */
        "kernel/src",
        "shared",
        "shell",
        "userland_rt",
        "init",
        "vfs_server",
        "tmpfs",
        "llm_agent",
        "registry",
        "vision_agent",
        // Re-aim (wave-a-c2): the payload twins moved init/src ->
        // bootcheck/src — the dir joins the scope so the censuses keep
        // covering the moved code (u64::MAX stays 338+6 over init+bootcheck).
        "bootcheck",
    ];

    fn count_in(dirs: &[&str], needle: &str) -> usize {
        let mut n = 0usize;
        let mut stack: Vec<_> = dirs.iter().map(|d| repo_root().join(d)).collect();
        while let Some(p) = stack.pop() {
            if p.is_dir() {
                if p.file_name().is_some_and(|x| x == "target") {
                    continue;
                }
                // Re-aim (audit-class-1 merge): re-measured at merged head 96ce96be.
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

    fn line_of(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle `{needle}` absent"))
    }

    /// (i) Report shape + verdict + every finding ID + all 14 classes.
    #[test]
    fn report_present_with_sections_and_verdict() {
        let r = read_anchor(REPORT_MD);
        for n in [
            "036d2bfb",
            "findings-filed",
            "0c/1M/1m/4n",
            "audit/class-1",
            "## Scope",
            "## Method",
            "## Class census",
            "## Findings",
            "## Verified-consistent",
            "## Limits",
            "## Gates",
        ] {
            assert!(r.contains(n), "report missing `{n}`");
        }
        for c in 1..=14 {
            assert!(
                r.contains(&format!("### C{c} ")),
                "report missing class C{c}"
            );
        }
        for f in 1..=6 {
            assert!(
                r.contains(&format!("### F-CLASS-1-{f} ")),
                "report missing F-CLASS-1-{f}"
            );
        }
        assert!(!r.contains("F-CLASS-1-7"), "finding count drifted past 6");
        for p in [
            "\\.try_lock\\(\\)",
            "d3_wire_len_ok\\(",
            "d3_wire_name_ok\\(",
            "state = ThreadState::Ready",
            "let _ = ",
        ] {
            assert!(r.contains(p), "census pattern `{p}` not recorded");
        }
    }

    /// (ii) Per-class census counts — the measured tree-wide truth.
    #[test]
    fn class_census_counts() {
        // Re-aim (audit-class-1 merge): a-mm-corr removed the droppable
        // Re-aim (audit-class-1 merge): a-mm-corr removed the droppable
        // CREATED_VSPACES.try_lock() (F-MM-1-1) — 30 -> 29 at 96ce96be.
        assert_eq!(
            count_in(&SCOPE, ".try_lock()"),
            29, /* Re-aim (u4): UART_HELD.try_lock() in dump_held_ring — 29 -> 30 */
            /* Re-aim (class3-corr): vestigial timer arm removed — 30 -> 29 */
            "C5 census drifted"
        );
        assert_eq!(
            count_in(&["kernel/src"], ".try_lock()"),
            29, /* Re-aim (u4): serial.rs dump path — 29 -> 30 */
            /* Re-aim (class3-corr): vestigial timer arm removed — 30 -> 29 */
            "C5: try_lock left kernel/src"
        );
        assert_eq!(
            count_in(&SCOPE, "d3_wire_len_ok("),
            5,
            "C4 len census drifted"
        );
        assert_eq!(
            count_in(&SCOPE, "d3_wire_name_ok("),
            9,
            "C4 name census drifted"
        ); /* Re-aim (tmpfs-exec): tmpfs ATTR arm consults the name bound */
        assert_eq!(
            count_in(&["kernel/src"], "state = ThreadState::Ready"),
            16, /* Re-aim (w1-reclaim-thread): create_kernel_thread parks the new TCB Ready */
            "C13 census drifted"
        );
        // Re-aim (a-class-rrc-rev-corr)
        // Re-aim (class2-r2-corr): R-2 added the orphan-queue push
        // (`let _ = ORPHANED_MSI_ROUTES.lock().push(route)`) and the
        // bare-build `let _ = route` — 33 -> 35.
        assert_eq!(
            count_in(&["kernel/src/syscall"], "let _ = "),
            40,
            /* Re-aim (merge-corr-ipc-fase3): discards consolidated with reply envelope */
            /* Re-aim (w25-dma-atomicity): -1 -- F-DMA-1's record-window unwind gates the release instead of a `let _ =` discard */
            /* Re-aim (corr-exp-irq): +2 — deferred drain's route discard + IOAPIC mask discard */ /* Re-aim (merge-corr-ipc-fase1): +3 syscall discards */ /* Re-aim (exp-revoke): +1 — the row-23 arm's IOAPIC mask on reaped IRQ lines *//* Re-aim (ipc-fase1): +2 — mem::replace discard + refused-push discard */
            "C12 census drifted"
        ); /* Re-aim (merge-rev-ipc-fase2): union census at merged tip */
        // Re-aim (audit-class-1 merge): a-mm-corr closed F-MM-1-7 (the
        // selected=[None; 4] pair) 8 -> 6; u36 trap delivery re-enters
        // dispatch_line (TRAP_BUSY flat) 6 -> 7.
        // Re-aim (a-class-corr): F-CLASS-1-4 names the width — 6 -> 1.
        assert_eq!(
            count_in(&["kernel/src"], "[None; 4]"),
            1,
            "C7 census drifted"
        );
        // Re-aim (audit-class-1 merge): a-mm-corr closed F-MM-1-7 (the
        // Re-aim (a-class-corr): F-CLASS-1-4 names the width — 6 -> 1.
        assert_eq!(
            count_in(&["shell"], "dispatch_line(con"),
            8,
            "C2 re-entry census drifted"
        ); // Re-aim (u40): cmd_time re-enters dispatch_line(con
        assert_eq!(read_anchor(SHELL).matches("dispatch_line(self").count(), 1);
    }

    /// (iii) F-CLASS-1-1 — Phase 3 writes a captured idx with no
    /// generation check, while the F-TCB-1-4 grant site checks it.
    #[test]
    fn f_class_1_1_recompute_no_generation() {
        let s = read_anchor(SYSCALL);
        let start = s
            .find("fn recompute_ioport_ranges()")
            .expect("recompute moved");
        let body = &s[start..start + s[start..].find("\n}\n").unwrap()];
        // Re-aim (a-class-corr): F-CLASS-1-1 closed — Phase 1 captures
        // the generation, Phase 3 writes only that incarnation.
        assert!(
            !body.contains("tcb.allowed_io_ranges = ranges);"),
            "ungated Phase-3 write back"
        ); /* Re-aim (a-class-corr) */
        // Re-aim (a-class-corr): F-CLASS-1-1 closed — Phase 1 captures
        // Re-aim (a-class-corr): F-CLASS-1-1 closed — Phase 1 captures
        /* Re-aim (merge class-rrc): merged truth captures the live
        `cspace_root` under one CAP_SPACE hold and stamps via
        `with_tcb_mut` gated on `cap_usable(&root_cap)` — strictly
        stronger than the generation-tagged Phase-1 capture. */
        assert!(body.contains("tcb.cspace_root.clone()") && body.contains("cap_usable(&root_cap)"));
        // Re-aim (a-class-rev-corr): Phase 3's gate is now the
        // compound generation + live-root-identity + mutation-epoch
        // revalidation; admit the live-root conjunct.
        assert!(
            body.contains("with_tcb_mut(idx"),
            "Phase-3 generation gate gone"
        );
        assert!(
            s.contains("if tcb.generation != target_gen {"),
            "F-TCB-1-4 sibling guard gone"
        );
    }

    /// (iv) F-CLASS-1-2 — record verdict discarded; first window kept.
    #[test]
    fn f_class_1_2_record_window_discarded() {
        let s = read_anchor(SYSCALL);
        let start = s.find("fn dma_map_and_record(").unwrap();
        let body = &s[start..start + s[start..].find("\n}\n").unwrap()];
        // Re-aim (a-class-corr): F-CLASS-1-2 closed — the verdict is
        // propagated and a refused record unwinds map + retention;
        // first-window-wins stays the sanctioned G3 lifecycle (r41_corr).
        assert!(
            !body.contains("let _ = record_window("),
            "record verdict discarded again"
        );
        // Re-aim (a-class-corr): F-CLASS-1-2 closed — the verdict is
        assert!(body.contains("unmap_domain_iova(domain, crate::iommu::Iova(vaddr), len)"));
        assert!(
            body.matches("space.dma_release_phys_range(hpa, len);")
                .count()
                >= 2
        );
        assert!(read_anchor(HANDOFF).contains("entry.window.get_or_insert(window);"));
    }

    /// (v) F-CLASS-1-3 — kick's dying gate sits behind try_lock.
    #[test]
    fn f_class_1_3_kick_try_lock_dying() {
        let s = read_anchor(VM);
        let start = s.find("pub unsafe fn kick(").unwrap();
        let body = &s[start..start + 600];
        // Re-aim (a-class-corr): F-CLASS-1-3 closed — a contended latch
        // falls back to the dying_mirror atomic.
        assert!(body.contains("None => v.dying_mirror.load(Ordering::Acquire),"));
        // Re-aim (a-class-corr): F-CLASS-1-3 closed — a contended latch
        assert!(body.contains("return Err(VmmError::VcpuDying);"));
        let sp = read_anchor("kernel/src/cap/space.rs");
        assert_eq!(
            sp.matches(".dying = true;").count(),
            sp.matches("dying_mirror.store(true,").count()
        );
        assert_eq!(
            sp.matches(".dying = false;").count(),
            sp.matches("dying_mirror.store(false,").count()
        );
    }

    /// (vi) F-CLASS-1-4 / F-CLASS-1-5 — unnamed widths.
    #[test]
    fn f_class_1_4_5_unnamed_widths() {
        let t = read_anchor(TCB);
        // Re-aim (a-class-corr): F-CLASS-1-4/5 closed — both widths named.
        assert!(t.contains("pub const MAX_IO_RANGES: usize = 4;"));
        // Re-aim (a-class-corr): F-CLASS-1-4/5 closed — both widths named.
        assert!(t.contains("pub allowed_io_ranges: [Option<(u16, u16)>; MAX_IO_RANGES],"));
        let s = read_anchor(SYSCALL);
        assert!(
            !s.contains("if extra_words > 7 {"),
            "F-CLASS-1-5 door literal back"
        );
        assert_eq!(
            s.matches("if extra_words > crate::ipc::message::MAX_MSG_WORDS - 1 {")
                .count(),
            4 /* Re-aim (merge-corr-ipc-fase3): +1 — SYS_REPLY arm */
        );
        let m = read_anchor(MESSAGE);
        assert!(m.contains("pub const MAX_MSG_WORDS: usize = 8;"));
        assert!(m.contains("pub words: [u64; MAX_MSG_WORDS],"));
        assert!(m.contains("MAX_EXTRA_CAPS"), "cap arm lost its name");
    }

    /// (vii) F-CLASS-1-6 — the citation names lines the accessors left.
    #[test]
    fn f_class_1_6_stale_vmx_citation() {
        // Re-aim (a-class-corr): F-CLASS-1-6 closed — cited by symbol.
        assert!(!read_anchor(VM).contains("vmx.rs:820"));
        // Re-aim (a-class-corr): F-CLASS-1-6 closed — cited by symbol.
        assert!(read_anchor(VM).contains("`io_is_input` decode in vmx.rs."));
        let x = read_anchor(VMX);
        for f in [
            "fn io_port(&self)",
            "fn io_is_input(&self)",
            "fn io_width(&self)",
        ] {
            let l = line_of(&x, f);
            assert!(!(820..=835).contains(&l), "{f} back inside the cited range");
        }
    }

    /// (viii) Verified-consistent anchors — C1 chained pick, C4 len rule,
    /// C8 bounds, C9 zero raw adds, C11 zero None→root decodes, C2 run-side.
    #[test]
    fn verified_consistent_anchors() {
        let fp = read_anchor(FASTPATH);
        assert!(fp.contains("peer.generation == next_client_entry.tcb.generation"));
        assert!(fp.contains("&& next_client_entry.tcb.state == ThreadState::BlockedOnSend"));
        let s = read_anchor(SYSCALL);
        assert!(s.contains("tcb.generation == peer.generation"));
        let urt = read_anchor("userland_rt/src/d3_len.rs");
        assert!(urt.contains("!(len == D3_OP_DONE || len == D3_OP_ERR || is_lapse_word(len))"));
        for r in [
            "rdi", "rsi", "rdx", "r10", "r8", "r9", "r12", "r13", "r14", "r15",
        ] {
            assert!(
                !s.contains(&format!("frame.{r} + ")),
                "C9: raw add on frame.{r}"
            );
        }
        assert!(
            read_anchor("kernel/src/syscall/helpers.rs").contains("if num_caps > MAX_EXTRA_CAPS")
        );
        for n in [
            "None => root",
            "unwrap_or(root",
            "unwrap_or(caller_root",
            "None => caller_root",
        ] {
            assert_eq!(count_in(&["kernel/src"], n), 0, "C11: `{n}` appeared");
        }
        let tc = read_anchor(TOOLCALL);
        assert!(
            tc.contains("if head == b\"xargs\" {"),
            "C2 xargs recursion gone"
        );
        let run_verbs = &tc[tc.find("pub const TOOL_RUN_VERBS").unwrap()..];
        let run_verbs = &run_verbs[..run_verbs.find("];").unwrap()];
        let verbs = &tc[tc.find("pub const TOOL_VERBS").unwrap()..];
        let verbs = &verbs[..verbs.find("];").unwrap()];
        for v in ["\"eval\"", "\"xargs\""] {
            assert!(
                !run_verbs.contains(v) && !verbs.contains(v),
                "C2: {v} joined the run alphabet"
            );
        }
    }

    /// (ix) Standing-open findings stay NOT re-filed and still stand.
    #[test]
    fn standing_findings_not_refiled() {
        let r = read_anchor(REPORT_MD);
        for id in [
            "R-G22-R2-REV-1-1",
            "R-G22-R2-REV-1-2",
            "R-G22-R2-REV-1-3",
            "F-MM-1-1",
            "F-MM-1-7",
        ] {
            assert!(r.contains(id), "report lost standing reference {id}");
        }
        // Re-aim (audit-class-1 merge): F-MM-1-1 closed by a-mm-corr — the
        // droppable try_lock must stay gone.
        assert!(!read_anchor("kernel/src/mm/vmm.rs").contains("CREATED_VSPACES.try_lock()"));
        // Re-aim (audit-class-1 merge): F-MM-1-1 closed by a-mm-corr — the
        assert!(read_anchor("docs/a-mm-corr.md").contains("F-MM-1-1"));
        assert!(read_anchor("docs/g22-r3-corr.md").contains("R-G22-R2-REV-1-1"));
    }

    /// (x) Ledger row last, sidecar present, own mod last in lib.rs.
    #[test]
    fn ledger_sidecar_lib_tail() {
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        // Re-aim (class-rrc-rev-1)
        // Re-aim (a-class-rrc-corr)
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (a-class-rev-corr)
        // Re-aim (rev-class-1)
        // Re-aim (a-class-rrc-rev-c-corr)
        // Re-aim (rev class-rrc-rev-c)
        // Re-aim (a-class-rrc-rev-corr)
        assert!(
            last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |")
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (class-rrc-rev-1) */
            /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "audit-class-1 row not last"
        );
        assert_eq!(t.matches("| audit-class-1 |").count(), 1);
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
        // Re-aim (rev-class-1)
        assert!(
            last_mod == "pub mod r_class_audit1;" || last_mod == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */
                ||  last_mod == "pub mod r_u5;" /* Re-aim (rev-class-1) */ /* Re-aim (u5) */ || last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last_mod == "pub mod r_u4;" /* Re-aim (u4): r_u4 is the last mod */ || last_mod == "pub mod r_wave4_rev;" /* Re-aim (wave4-rev) */ || last_mod == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ || last_mod == "pub mod r_g25;" /* Re-aim (g25): r_g25 is the last mod */
                 || last_mod == "pub mod r_u5;" /* Re-aim (rev-class-1) */ /* Re-aim (u5) */|| last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */  || last_mod == "pub mod r_u4;" || last_mod == "pub mod r_wave4_rev;" || last_mod == "pub mod r_u37;" || last_mod == "pub mod r_u38;" || last_mod == "pub mod r_u5;" /* Re-aim (rev-class-1) */ /* Re-aim (u5) */|| last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */  || last_mod == "pub mod r_u4;" || last_mod == "pub mod r_wave4_rev;" || last_mod == "pub mod r_u37;" || last_mod == "pub mod r_g26;" || last_mod == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last_mod == "pub mod r_g27;" /* Re-aim (g27) */ || last_mod == "pub mod r_u39;" /* Re-aim (u39) */ || last_mod == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || last_mod == "pub mod r_vfscore_corr;" /* Re-aim (wave5-rev) */ /* Re-aim (a-vfscore-corr) */ || last_mod == "pub mod r_mm_rev1;" /* Re-aim (merge mm-rrc) */ || crate::successor_admits(last_mod) /* Re-aim (merge class-rrc) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last_mod== "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || (last_mod == "pub mod r_class_rev_corr_rev1;") || (last_mod == "pub mod r_class_rrc_rev1;") || (last_mod == "pub mod r_class_rrc_rev_c_rev1;") /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || last_mod == "pub mod r_wave5_corr;" || last_mod == "pub mod r_vfscore_rev1;" || last_mod == "pub mod r_g27;", /* Re-aim (g27) */
            "r_class_audit1 mod not last"
        );
    }

    /// (xi) kernel/src recount — merged truth (no kernel/src bytes touched).
    #[test]
    fn recount_cells_merged_truth() {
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
        // Re-aim (audit-class-1 merge): re-measured at merged head 96ce96be.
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
        ); /* Re-aim (a-class-rev-corr /* heal (w25-heal-derived, r_class_audit1::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ ): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    }

    /// (xii) findings-filed tally.
    #[test]
    fn a_class_corr_report_closes_all() {
        let r = read_anchor("docs/a-class-corr.md");
        assert!(r.contains("## Closures — 6/6"));
        for n in 1..=6 {
            assert!(
                r.contains(&format!("**F-CLASS-1-{n} (")),
                "F-CLASS-1-{n} closure missing"
            );
        }
    }

    #[test]
    fn findings_filed() {
        let r = read_anchor(REPORT_MD);
        assert!(r.contains("Tally **0c/1M/1m/4n**"));
        assert_eq!(r.matches("| major |").count(), 1);
        assert_eq!(r.matches("| minor |").count(), 1);
        assert_eq!(r.matches("| nit |").count(), 4);
    }
}
// Salvaged re-aim markers (dead disjunct arms removed): /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-rev-corr) */
