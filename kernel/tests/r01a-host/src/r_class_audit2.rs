//! Lane `audit/class-2` (r_class_audit2): the second class-scoped audit
//! cycle — C7/C9/C14 made exhaustive, new classes C15 (check-then-use
//! windows) and C16 (ReadOnly-posture escape) censused tree-wide, and the
//! C1–C13 families re-censused on the af8f300f..5697bb55 delta only.
//! Verdict `findings-filed` — **0c/0M/2m/5n**. Audit lanes fix nothing
//! outside their own pins; each finding pin stands on the offending shape
//! verbatim so a fix (or a drift) flips it.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit-class-2.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class_audit2.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LOADER: &str = "init/src/loader.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SHELL: &str = "shell/src/main.rs";
    const TOOLCALL_RT: &str = "userland_rt/src/toolcall.rs";
    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const CAPCHAIN: &str = "kernel/src/pci/capchain.rs";
    const IOMMU: &str = "kernel/src/iommu/mod.rs";

    const SCOPE: [&str; 10] = [
        "kernel/src", "shared", "shell", "userland_rt", "init", "vfs_server",
        "tmpfs", "llm_agent", "registry", "vision_agent",
    ];

    fn count_in(dirs: &[&str], needle: &str) -> usize {
        let mut n = 0usize;
        let mut stack: Vec<_> = dirs.iter().map(|d| repo_root().join(d)).collect();
        while let Some(p) = stack.pop() {
            if p.is_dir() {
                if p.file_name().is_some_and(|x| x == "target") {
                    continue;
                }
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

    /// The body of `fn spawn_agent`'s PT_LOAD staging loop — from its phdr
    /// walk head to the first `\n}` after it.
    fn spawn_agent_staging_loop(src: &str) -> &str {
        let f = src.find("pub fn spawn_agent(").expect("spawn_agent moved");
        let l = src[f..]
            .find("for i in 0..phnum {")
            .map(|i| f + i)
            .expect("staging loop moved");
        &src[l..l + src[l..].find("safetensors").unwrap_or(4000).min(4000)]
    }

    /// (i) Report shape + verdict + every finding ID + all 16 classes.
    #[test]
    fn report_present_with_sections_and_verdict() {
        let r = read_anchor(REPORT_MD);
        for n in [
            "5697bb55", "findings-filed", "0c/0M/2m/5n", "audit/class-2",
            "## Scope", "## Method", "## Class census", "## Findings",
            "## Verified-consistent", "## Limits", "## Gates",
        ] {
            assert!(r.contains(n), "report missing `{n}`");
        }
        for c in 1..=16 {
            assert!(r.contains(&format!("### C{c} ")), "report missing class C{c}");
        }
        for f in 1..=7 {
            assert!(r.contains(&format!("### F-CLASS-2-{f} ")), "report missing F-CLASS-2-{f}");
        }
        assert!(!r.contains("F-CLASS-2-8"), "finding count drifted past 7");
        for p in [
            "phdr_offset",
            "quiesce_msi_route",
            "SCRIPT_RO_VERBS",
            "hops >= 32",
            "with_tcb_mut",
        ] {
            assert!(r.contains(p), "census pattern `{p}` not recorded");
        }
    }

    /// (ii) Census cells — the measured truth at 5697bb55.
    #[test]
    fn class_census_counts() {
        assert_eq!(count_in(&SCOPE, ".try_lock()"), 30, "C5 census drifted");
        assert_eq!(count_in(&SCOPE, "u64::MAX"), 1193, "C4 census drifted");
        assert_eq!(
            count_in(&["init"], "phdr_offset = phoff + i * size_of::<Elf64_Phdr>()"),
            4,
            "C9 phdr-loop census drifted"
        );
        assert_eq!(
            count_in(&["init"], "retype_frame_4k_into(current_frame_slot)"),
            6,
            "C9 slot-march census drifted"
        );
        assert_eq!(
            count_in(&["shell"], "variable table full (16 vars)"),
            2,
            "C7 message-literal census drifted"
        );
        assert_eq!(
            count_in(&["kernel/src"], "extra_words must be <= 7"),
            2,
            "C7 message-literal census drifted"
        );
        assert_eq!(
            count_in(&SCOPE, "script_ro_stage_ok"),
            3,
            "C16 helper census drifted"
        );
        assert_eq!(
            count_in(&SCOPE, "quiesce_msi_route(&route)"),
            1,
            "C15 sweep census drifted"
        );
    }

    /// (iii) F-CLASS-2-1 — spawn_agent's staging loop still carries the raw
    /// arithmetic the A-I1-2/F-MEM-1-7 family fixed in both siblings.
    #[test]
    fn f_class_2_1_spawn_agent_raw_staging() {
        let l = read_anchor(LOADER);
        let body = spawn_agent_staging_loop(&l);
        // The offending shapes verbatim.
        assert!(
            body.contains("let phdr_offset = phoff + i * size_of::<Elf64_Phdr>();")
                && body.contains("if phdr_offset + size_of::<Elf64_Phdr>() > elf_data.len() {"),
            "spawn_agent phdr walk gained checked_add"
        );
        assert!(
            body.contains("let end_page = (p_vaddr + p_memsz + 0xFFF) & !0xFFF;"),
            "spawn_agent end_page wrap closed"
        );
        assert!(
            body.contains("retype_frame_4k_into(current_frame_slot)")
                && body.contains("current_frame_slot += 1;"),
            "spawn_agent slot march changed"
        );
        assert!(
            !body.contains("_FRAME_END") && !body.contains("checked_add(phdr.p_memsz)"),
            "spawn_agent staging loop gained the sibling validator — close F-CLASS-2-1"
        );
        // The siblings keep their fixes (drift witnesses, pinned live).
        let d = &l[l.find("pub(crate) fn elf_demand_pages").unwrap()..];
        assert!(d.contains("checked_add(phdr.p_memsz)"), "elf_demand_pages lost its validator");
        let dd = &l[l.find("pub fn spawn_driver_domain").unwrap()..];
        assert!(
            dd.contains("stage >= spec.stage_span.limit") && dd.contains("spawn_unwind(spec"),
            "driver-domain staging lost its band bound or unwind"
        );
    }

    /// (iv) F-CLASS-2-2 — the IRQ sweep drops BOUND_INTERRUPTS then writes
    /// the captured route's IRTE with no ownership re-check.
    #[test]
    fn f_class_2_2_irq_sweep_quiesce_window() {
        let s = read_anchor(SYSCALL);
        let drop_at = s.find("drop(registry);\n                if let Some(route) = bound.msi {")
            .expect("IRQ sweep drop→quiesce sequence moved");
        let tail = &s[drop_at..drop_at + 400];
        assert!(
            tail.contains("quiesce_msi_route(&route)"),
            "quiesce no longer rides the captured route"
        );
        // F-IOMMU-1-16's bound still stands (cited, not refiled).
        assert!(
            read_anchor(IOMMU).contains("route.irte_index >= entries"),
            "quiesce index bound regressed"
        );
        // The window: BOUND_INTERRUPTS evicts then drops before the write.
        assert!(
            s.contains("entry.notification.cdt_gen\n                                == bound.notification.cdt_gen"),
            "same_entry gen compare moved"
        );
    }

    /// (v) F-CLASS-2-3 — usable-RAM probe adds `region.start + region.size`
    /// raw on BootInfo-derived fields.
    #[test]
    fn f_class_2_3_region_end_unchecked() {
        let c = read_anchor(CAPSPACE);
        assert!(
            c.contains("window_end <= region.start + region.size"),
            "F-CLASS-2-3 unchecked region bound closed"
        );
        assert!(
            c.contains("checked_add") && c.contains("window_end"),
            "the window_end checked_add sibling vanished"
        );
    }

    /// (vi) F-CLASS-2-4 — refusal strings bake count literals the consts own.
    #[test]
    fn f_class_2_4_message_literals() {
        let sh = read_anchor(SHELL);
        assert_eq!(
            sh.matches(": variable table full (16 vars)").count(),
            2,
            "SHELL_VARS_MAX message literal drifted"
        );
        assert!(sh.contains("const SHELL_VARS_MAX: usize = 16;"));
        let s = read_anchor(SYSCALL);
        assert_eq!(
            s.matches(": extra_words must be <= 7").count(),
            2,
            "MAX_MSG_WORDS-1 message literal drifted"
        );
        assert_eq!(
            s.matches("if extra_words > crate::ipc::message::MAX_MSG_WORDS - 1 {").count(),
            2,
            "F-CLASS-1-5 named check regressed"
        );
    }

    /// (vii) F-CLASS-2-5 — the door's MSI-X walk bound (32) diverges from
    /// the shared standard-list bound (48).
    #[test]
    fn f_class_2_5_divergent_cap_hop_bounds() {
        let e = read_anchor(ECAM);
        assert!(
            e.contains("hops >= 32"),
            "door MSI-X walk bound renamed — reconcile with capchain::MAX_STANDARD_CAP_HOPS"
        );
        let cc = read_anchor(CAPCHAIN);
        assert!(
            cc.contains("pub(crate) const MAX_STANDARD_CAP_HOPS: usize = 48;"),
            "shared standard-list bound moved"
        );
    }

    /// (viii) F-CLASS-2-6 — three same-file `:NNNN` citations name stale
    /// lines.
    #[test]
    fn f_class_2_6_stale_line_citations() {
        let l = read_anchor(LOADER);
        let cite = "the :1115 agent loop";
        assert!(l.contains(cite), "loader stale cite moved");
        let line1115 = l.lines().nth(1114).unwrap_or("");
        assert!(
            line1115.contains("retype_notification"),
            ":1115 is again the member-bounds clamp — citation healed"
        );
        let sc = read_anchor(SCHED);
        assert!(sc.contains("the :1271 mark flipped the record's committed bit"));
        // The cited line no longer holds the flip — it lives inside
        // `mark_dying_commit_pending_exit` (`slot.3 = true`).
        let flip = sc
            .lines()
            .position(|l| l.contains("slot.3 = true;"))
            .map(|i| i + 1)
            .expect("commit flip gone");
        assert_ne!(flip, 1271, ":1271 again names the commit flip — citation healed");
        let c = read_anchor(CAPSPACE);
        assert!(c.contains("(:1701)"));
        // The slot-walk liveness gate the cite names sits inside
        // `lookup_slot_cap`, not at :1701.
        let gate = c
            .lines()
            .position(|l| l.contains("if !self.cap_names_live_object(&cap) || !Self::cap_edge_valid(&cap)"))
            .map(|i| i + 1)
            .expect("slot-walk liveness gate gone");
        assert_ne!(gate, 1701, ":1701 again names the liveness gate — citation healed");
    }

    /// (ix) F-CLASS-2-7 — `stage_lines` narrows offsets via `as u16` riding
    /// `TOOL_WIN_MAX = D3_BULK_MAX = 4096` with no compile-time tie.
    #[test]
    fn f_class_2_7_u16_narrowing_untied() {
        let t = read_anchor(TOOLCALL_RT);
        let s = t.find("fn stage_lines(").expect("stage_lines moved");
        let body = &t[s..s + t[s..].find("\n}\n").unwrap()];
        assert!(body.contains("as u16"), "stage_lines narrowing closed");
        assert!(t.contains("const TOOL_WIN_MAX: usize = d3::D3_BULK_MAX;"));
        assert!(
            !t.contains("TOOL_WIN_MAX <= u16::MAX"),
            "a const tie appeared — close F-CLASS-2-7"
        );
    }

    /// (x) C16 conformant anchors — the RO gate covers every entry and fails
    /// closed on unlisted heads.
    #[test]
    fn c16_ro_gate_conformant() {
        let sh = read_anchor(SHELL);
        assert_eq!(
            sh.matches("if unsafe { SCRIPT_CAP && SCRIPT_RO }").count(),
            2,
            "RO gate sites drifted"
        );
        assert!(sh.contains("struct ScriptRoGuard(bool);"));
        assert!(sh.contains("impl Drop for ScriptRoGuard {"));
        assert_eq!(
            sh.matches("u26_refuse(con, \"script\", \": read-only\");").count(),
            2,
            "RO refusal drifted"
        );
        let tc = read_anchor(TOOLCALL);
        assert!(tc.contains("pub const SCRIPT_RO_VERBS: [&str; 46] = ["));
        assert!(tc.contains("fn script_ro_stage_ok("));
        let rt = read_anchor(TOOLCALL_RT);
        assert!(rt.contains("fn exec_script_ro(&mut self, lines: &[u8], out: &mut [u8]) -> ExecOut;"));
    }

    /// (xi) C15 conformant anchors — the fused-hold fixes stay landed.
    #[test]
    fn c15_fused_hold_anchors() {
        let s = read_anchor(SYSCALL);
        // F-CLASS-1-1 shape: recompute captures the live root under the
        // CAP_SPACE hold, gated on cap_usable.
        assert!(s.contains("tcb.cspace_root.clone()"));
        assert!(s.contains("cap_usable(&root_cap)"));
        // Gen-tagged revalidations stay.
        assert!(s.contains("set_thread_priority(current_idx, priority, Some(bound_gen))")
            || s.contains("Some(target_gen)"));
        assert!(s.contains("destroy_vspace(bound_vspace, bound_generation)"));
    }

    /// (xii) Ledger row last, sidecar present, own mod last in lib.rs.
    #[test]
    fn ledger_sidecar_lib_tail() {
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        assert!(
            last.starts_with("| audit-class-2 |") || crate::successor_admits(last.trim()),
            "audit-class-2 row not last"
        );
        assert_eq!(t.matches("| audit-class-2 |").count(), 1);
        let sc = read_anchor(SIDECAR);
        for n in ["test result: ok.", "PASS: frozen surface identical", "Finished `dev` profile"] {
            assert!(sc.contains(n), "sidecar missing `{n}`");
        }
        let lib = read_anchor(LIB_RS);
        let last_mod = lib.lines().filter(|l| l.starts_with("pub mod ")).last().unwrap();
        assert!(
            last_mod == "pub mod r_class_audit2;" || crate::successor_admits(last_mod),
            "r_class_audit2 mod not last"
        );
    }

    /// (xiii) kernel/src recount — measured at 5697bb55.
    #[test]
    fn recount_cells() {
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
        assert_eq!((files, loc, unsafe_n, asm_n), (246, 148_753, 574, 138));
    }

    /// (xiv) C9 register-direct stays closed; C11 decode census stays zero.
    #[test]
    fn c9_c11_invariants_hold() {
        let s = read_anchor(SYSCALL);
        for r in ["rdi", "rsi", "rdx", "r10", "r8", "r9", "r12", "r13", "r14", "r15"] {
            assert!(!s.contains(&format!("frame.{r} + ")), "C9: raw add on frame.{r}");
        }
        for n in ["None => root", "unwrap_or(root", "unwrap_or(caller_root", "None => caller_root"] {
            assert_eq!(count_in(&["kernel/src"], n), 0, "C11: `{n}` appeared");
        }
    }

    #[test]
    fn findings_filed() {
        let r = read_anchor(REPORT_MD);
        assert!(r.contains("Tally **0c/0M/2m/5n**"));
        assert_eq!(r.matches("| minor |").count(), 2);
        assert_eq!(r.matches("| nit |").count(), 5);
        assert_eq!(r.matches("| critical |").count() + r.matches("| major |").count(), 0);
        // Standing-open cites (not refiled) present in the report.
        for id in ["m-I1-2", "F-IOMMU-1-16", "R-INIT-REV-1-1"] {
            assert!(r.contains(id), "report lost standing reference {id}");
        }
    }
}
