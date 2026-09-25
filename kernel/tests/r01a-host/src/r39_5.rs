//! Phase 39.5 (p39/5-f22): the roadmap's named pair dispositioned (H) —
//! structural `read_anchor` pins only, zero functional change, zero ABI
//! rows (P39-R5).
//!
//! **F-22-12 — terminal disposition (a): pinned host-structural.** The
//! residual invariant "no gs-relative access in the syscall-exit-window
//! handlers" (`syscall.rs` slowpath + fastpath `20:` exit windows +
//! `context.rs` `fastpath_resume_trampoline`) is now pinned over a
//! bounded window: each F-22-12 marker → the following `"sysretq"` must
//! contain exactly `swapgs`/`sysretq` and nothing else; the window's
//! reachable-handler side — `isr_common_stub` (the only asm that can run
//! in-window), the `{NMI, #DF, #MC}` dispatch set (the non-maskable
//! vectors — the only deliveries possible while IF=0, `IA32_FMASK`
//! 0x47700 covering bit 9), and their Rust handler bodies — carries no
//! `gs:` segment override; and a kernel-wide sweep proves `gs:[` exists
//! only in the two named out-of-window sites (`syscall.rs` entry +
//! fastpath-mid, `mm/usercopy.rs` recovery windows) and `swapgs` only in
//! the three pinned files. A `gs:` site appearing anywhere else — in a
//! serial/halt/scheduler helper a handler could transitively reach —
//! fails the whitelist.
//!
//! **F-22-1 — dispositioned: stays a formal deferral named at its
//! owner.** The deferral's home doc's own record convention
//! (`### Recorded dispositions (Phase 39.5)` status tail on
//! `R0_E1_RING3_ABI_CONTRACT.md`) records the disposition and names the
//! owner — the ABI freeze's venue, Phase 40.2's wire review — verbatim.
//! The deferral's text itself stands unchanged (zero contract text,
//! P39-R5); the ledger row carries the verdict.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const SYSCALL_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const CONTEXT_RS: &str = "kernel/src/arch/x86_64/context.rs";
    const IDT_RS: &str = "kernel/src/arch/x86_64/idt.rs";
    const INTERRUPTS_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const CONTRACT_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";

    /// Extract the asm instruction strings from a bounded source region:
    /// every line whose trimmed text opens with `"` contributes the text
    /// up to the closing `"` (the `sym`/operand tail lines are unquoted
    /// and never collected). `//` comment lines never contribute.
    fn asm_instrs(region: &str) -> Vec<String> {
        let mut out = Vec::new();
        for line in region.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix('"') {
                let end = rest.find('"').unwrap_or(rest.len());
                out.push(rest[..end].to_string());
            }
        }
        out
    }

    /// A `gs:` segment override — `gs:[`, `gs:0`, ` gs:` — where the `g`
    /// starts a word (the byte before is not alphanumeric/`_`), so
    /// `rflags:`/`regs:`/`flags:` fields and the `swapgs` instruction
    /// never false-match.
    fn has_gs_override(text: &str) -> bool {
        let b = text.as_bytes();
        for (i, _) in text.match_indices("gs:") {
            let ok = i == 0
                || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
            if ok {
                return true;
            }
        }
        false
    }

    /// F-22-12 (i) — the three exit windows are gs-free by construction:
    /// from each `F-22-12 invariant` marker to the following `"sysretq"`
    /// instruction the only asm present is `swapgs` then `sysretq`, and
    /// the user-RSP restore immediately precedes the marker (the window
    /// bound). Marker counts pin the site set: syscall.rs ×2 (slowpath
    /// + fastpath `20:`), context.rs ×1 (`fastpath_resume_trampoline`).
    #[test]
    fn f22_12_exit_windows_carry_only_swapgs_sysretq() {
        for (rel, expected_markers, rsp_restore) in [
            (SYSCALL_RS, 2usize, "\"mov rsp, [rsp"),
            (CONTEXT_RS, 1usize, "\"mov rsp, [rsp"),
        ] {
            let src = read_anchor(rel);
            let markers: Vec<usize> = src
                .match_indices("F-22-12 invariant")
                .map(|(i, _)| i)
                .collect();
            assert_eq!(
                markers.len(),
                expected_markers,
                "{rel}: F-22-12 marker count drifted — the pinned site set changed"
            );
            for pos in markers {
                // the window bound: the user-RSP restore immediately
                // precedes the marker (within 15 lines).
                let head: Vec<&str> = src[..pos].lines().collect();
                let tail = &head[head.len().saturating_sub(15)..];
                assert!(
                    tail.iter().any(|l| l.contains(rsp_restore)),
                    "{rel}: no user-RSP restore before the F-22-12 marker — \
                     the window bound moved"
                );

                // bounded window: marker → first quoted `"sysretq"` line.
                let window_src = &src[pos..];
                let end = window_src
                    .lines()
                    .position(|l| l.contains("\"sysretq\""))
                    .unwrap_or_else(|| {
                        panic!("{rel}: F-22-12 marker has no following sysretq")
                    });
                let window: String = window_src
                    .lines()
                    .take(end + 1)
                    .collect::<Vec<_>>()
                    .join("\n");

                let instrs = asm_instrs(&window);
                for instr in &instrs {
                    assert!(
                        !has_gs_override(instr),
                        "{rel}: gs-relative access inside the syscall-exit \
                         window: `{instr}`"
                    );
                }
                assert_eq!(
                    instrs,
                    vec!["swapgs".to_string(), "sysretq".to_string()],
                    "{rel}: the exit window no longer reduces to \
                     swapgs;sysretq — the in-window instruction set grew: \
                     {instrs:?}"
                );
            }
        }
    }

    /// F-22-12 (ii) — `isr_common_stub` (the only instruction path an
    /// in-window delivery can take): zero `gs:` overrides, and the two
    /// `swapgs` sit behind contiguous Ring-3 CS checks — `test [rsp+24],3
    /// ; jz 1f ; swapgs ; 1:` on entry, `test [rsp+8],3 ; jz 2f ; swapgs
    /// ; 2: ; iretq` on exit. An in-window interrupt (interrupted CS is
    /// kernel — RPL 0) skips both doors: it never swaps (kernel GS stays
    /// parked in KERNEL_GS_BASE) and the stub itself performs no
    /// gs-relative memory access, so a handler delivered in-window sees
    /// the user's GS only through Rust code that contains no `gs:`.
    #[test]
    fn f22_12_isr_common_stub_is_gs_free_and_ring3_gated() {
        let src = read_anchor(IDT_RS);
        let start = src
            .find("extern \"C\" fn isr_common_stub()")
            .expect("isr_common_stub missing");
        let end = src[start..]
            .find("sym interrupt_dispatch")
            .expect("isr_common_stub dispatch operand missing");
        let stub = &src[start..start + end];

        let instrs = asm_instrs(stub);
        for instr in &instrs {
            assert!(
                !has_gs_override(instr),
                "isr_common_stub performs gs-relative access in-window: `{instr}`"
            );
        }
        assert_eq!(
            instrs.iter().filter(|i| *i == "swapgs").count(),
            2,
            "isr_common_stub's swapgs count drifted — an unguarded swap \
             would break in-window GS discipline"
        );

        // entry door — contiguous: test ; jz ; swapgs ; label
        let at = instrs
            .iter()
            .position(|i| i == "test qword ptr [rsp + 24], 3")
            .expect("entry CS test missing");
        assert_eq!(
            &instrs[at..at + 4],
            &["test qword ptr [rsp + 24], 3", "jz 1f", "swapgs", "1:"][..],
            "entry door no longer reads test;jz;swapgs;1: — \
             a kernel-CS delivery must skip the swap"
        );

        // exit door — contiguous: test ; jz ; swapgs ; label ; iretq
        let at = instrs
            .iter()
            .position(|i| i == "test qword ptr [rsp + 8], 3")
            .expect("exit CS test missing");
        assert_eq!(
            &instrs[at..at + 5],
            &[
                "test qword ptr [rsp + 8], 3",
                "jz 2f",
                "swapgs",
                "2:",
                "iretq",
            ][..],
            "exit door no longer reads test;jz;swapgs;2:;iretq"
        );
    }

    /// F-22-12 (iii) — the in-window-reachable set is gs-free end to end.
    /// With IF masked (the `IA32_FMASK` literal pins bit 9) only the
    /// non-maskable vectors can deliver in-window; those three vectors
    /// are exactly the IST-stacked IDT entries (NMI=2, #DF=8, #MC=18 —
    /// every other `set(` passes ist 0), dispatching to named Rust
    /// handlers whose bodies name no `gs`/`swapgs`/usercopy site, in a
    /// file containing zero `gs:` overrides anywhere.
    #[test]
    fn f22_12_in_window_vector_set_is_gs_free() {
        let sysc = read_anchor(SYSCALL_RS);
        let intr = read_anchor(INTERRUPTS_RS);
        let idt = read_anchor(IDT_RS);

        // IF=0 premise: the literal FMASK value masks IF (bit 9, 0x200)
        // — the standing 22.4b guarantee that only non-maskable vectors
        // can enter the window.
        assert!(
            sysc.contains("let fmask = 0x47700;"),
            "IA32_FMASK literal changed — the IF=0 premise needs re-verification"
        );
        assert_eq!(0x47700u32 & 0x200, 0x200, "fmask lost the IF bit");

        // interrupts.rs — zero gs-relative access in the whole file
        // (Rust bodies can only reach `gs:` through inline asm).
        assert!(
            !has_gs_override(&intr),
            "interrupts.rs gained a gs-relative access — the in-window \
             handler file must stay gs-free"
        );

        // the three reachable handlers' bodies name no gs path
        for handler in [
            "nmi_handler",
            "double_fault_handler",
            "machine_check_handler",
        ] {
            let start = intr
                .find(&format!("pub extern \"C\" fn {handler}"))
                .unwrap_or_else(|| panic!("{handler} missing"));
            let rest = &intr[start..];
            let end = rest[10..]
                .find("pub extern \"C\" fn")
                .map(|i| i + 10)
                .unwrap_or(rest.len());
            let body = &rest[..end];
            assert!(
                !has_gs_override(body),
                "{handler} carries a gs-relative access — an in-window \
                 handler must stay gs-free"
            );
            for needle in [
                "swapgs",
                "usercopy",
                "copy_from_user",
                "copy_to_user",
                "CPU_LOCAL",
            ] {
                assert!(
                    !body.contains(needle),
                    "{handler} names `{needle}` — an in-window handler may \
                     never reach a gs-relative site"
                );
            }
        }

        // the reachable set: vectors {2,8,18} dispatch to the named
        // handlers and are the only IST-stacked entries.
        for needle in [
            "2 => nmi_handler",
            "8 => double_fault_handler",
            "18 => machine_check_handler",
        ] {
            assert!(idt.contains(needle), "idt dispatch lost `{needle}`");
        }
        let init = &idt[idt.find("pub fn init()").expect("idt::init missing")..];
        let mut ist_lines = 0usize;
        for line in init.lines() {
            let t = line.trim();
            if !t.starts_with("set(") {
                continue;
            }
            if t.contains("IST_INDEX") {
                ist_lines += 1;
                assert!(
                    t.starts_with("set(2,")
                        || t.starts_with("set(8,")
                        || t.starts_with("set(18,"),
                    "an IST stack was assigned outside the non-maskable \
                     set: {t}"
                );
            } else {
                assert!(
                    t.ends_with(", 0);") || t.ends_with(", 0)"),
                    "non-IST vector gate lost ist=0: {t}"
                );
            }
        }
        assert_eq!(ist_lines, 3, "the IST-stacked vector set drifted");
        for needle in [
            "set(2, isr_2, (tss::NMI_IST_INDEX + 1) as u8)",
            "set(8, isr_8, (tss::DOUBLE_FAULT_IST_INDEX + 1) as u8)",
            "set(18, isr_18, (tss::MACHINE_CHECK_IST_INDEX + 1) as u8)",
        ] {
            assert!(idt.contains(needle), "idt lost the IST row `{needle}`");
        }
    }

    /// F-22-12 (iv) — the kernel-wide whitelist: the only files that may
    /// contain a `gs:[` override are `syscall.rs` (entry + fastpath-mid,
    /// all pre-window per pin (i)) and `mm/usercopy.rs` (recovery-window
    /// setup, mid-syscall); the only files that may contain `swapgs` are
    /// the three pinned doors; selector loads (`mov gs,`) are the two
    /// init-time sites (GDT init + the AP bootstrap `global_asm!`).
    /// Anything outside this set — serial, halt, scheduler, any helper
    /// an in-window handler could transitively reach — fails the pin.
    #[test]
    fn f22_12_kernel_wide_gs_site_whitelist() {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for ent in std::fs::read_dir(dir).unwrap() {
                let p = ent.unwrap().path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    out.push(p);
                }
            }
        }
        let mut files = Vec::new();
        walk(&repo_root().join("kernel/src"), &mut files);

        let mut gs_override = std::collections::BTreeSet::new();
        let mut swapgs_sites = std::collections::BTreeSet::new();
        let mut gs_sel_load = std::collections::BTreeSet::new();
        for p in &files {
            // lossy: the swept tokens are ASCII; a non-UTF-8 byte can't
            // forge or hide a `gs:`/swapgs/`mov gs,` match.
            let bytes = std::fs::read(p).unwrap();
            let text = String::from_utf8_lossy(&bytes);
            let rel = p
                .strip_prefix(repo_root())
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if has_gs_override(&text) {
                gs_override.insert(rel.clone());
            }
            if text.contains("swapgs") {
                swapgs_sites.insert(rel.clone());
            }
            if text.contains("mov gs,") {
                gs_sel_load.insert(rel);
            }
        }

        assert_eq!(
            gs_override,
            [
                "kernel/src/arch/x86_64/syscall.rs".to_string(),
                "kernel/src/mm/usercopy.rs".to_string(),
            ]
            .into_iter()
            .collect(),
            "gs:[ override outside the whitelist: {gs_override:?}"
        );
        assert_eq!(
            swapgs_sites,
            [
                "kernel/src/arch/x86_64/context.rs".to_string(),
                "kernel/src/arch/x86_64/idt.rs".to_string(),
                "kernel/src/arch/x86_64/syscall.rs".to_string(),
            ]
            .into_iter()
            .collect(),
            "swapgs outside the whitelist: {swapgs_sites:?}"
        );
        assert_eq!(
            gs_sel_load,
            [
                "kernel/src/arch/x86_64/gdt.rs".to_string(),
                "kernel/src/arch/x86_64/smp.rs".to_string(),
            ]
            .into_iter()
            .collect(),
            "a `mov gs,` selector load outside init: {gs_sel_load:?}"
        );
    }

    /// F-22-1 — the register-only-replies deferral is dispositioned at
    /// its owner, text untouched: the Phase-22.4e entry stays verbatim
    /// (`SYS_REPLY_RECV` extra reply words rejected; multi-word reply
    /// channel = an ABI amendment deferred pending an ADR), and the
    /// contract doc's own record convention gains the Phase-39.5
    /// recorded-disposition tail naming the deferral's owner — the ABI
    /// freeze's venue, Phase 40.2's wire review — with zero ABI rows /
    /// zero contract text consumed (P39-R5). The PLAN-PHASE39 ledger row
    /// carries both verdicts at END.
    #[test]
    fn f22_1_deferral_dispositioned_at_its_owner() {
        let doc = read_anchor(CONTRACT_MD);
        for needle in [
            // the standing deferral, verbatim — text never touched
            "F-22-1 — formal deferral",
            "ADR-0010 register-only replies stand",
            "deferred pending an ADR",
            // the 39.5 disposition record — the doc's own tail convention
            "### Recorded dispositions (Phase 39.5)",
            "named at its owner",
            "40.2",
            "zero ABI rows",
        ] {
            assert!(
                doc.contains(needle),
                "{CONTRACT_MD} missing `{needle}`"
            );
        }

        let plan = read_anchor("PLAN-PHASE39.md");
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE39.md missing the ledger")
            .split("## Sign-off")
            .next()
            .expect("ledger unterminated");
        // appended at END: the 39.5 row follows every earlier 39.* row
        // (later lanes append after it by the same rule — assert the
        // order, never last-position, so their appends can't break this).
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| 39"))  /* Re-aim (g24) */
            .collect();
        let at = rows
            .iter()
            .position(|l| l.starts_with("| 39.5 |") )
            .expect("ledger missing the 39.5 row");
        for (i, l) in rows.iter().enumerate() {
            if i != at {
                // Exact row ids (stale-pin refresh at 39.2-cycle —
                // `| 39.2-cycle |` is the audit row, not the 39.2 row,
                // and must not be caught by the prefix check).
                let lower = ["| 39-plan |", "| 39.1 |", "| 39.2 |", "| 39.3 |", "| 39.4 |"]
                    .iter()
                    .any(|p| l.starts_with(p));
                assert!(
                    !lower || i < at,
                    "the 39.5 row was not appended at END — it precedes {l}"
                );
            }
        }
        let row = rows[at];
        for needle in [
            "F-22-12",
            "pinned host-structural",
            "no gs-relative access",
            "F-22-1",
            "formal deferral",
            "named at its owner",
            "40.2",
            "zero ABI rows",
            "r39_5",
            "phase39 39.5:",
        ] {
            assert!(row.contains(needle), "ledger row 39.5 missing `{needle}`");
        }
    }
}
