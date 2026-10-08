//! W25-VMX-EPT lane -- the kernel-src grant closing the two
//! findings the audit ledger (docs/tracku/AUDIT_FINDINGS.md)
//! assigned `w25-vmx-ept | IN-LANE` (the w25-sched-idle /
//! w25-cap-destroy fix-lane precedent):
//!
//!   F-VMX-01 (P1, unmap keeps stale access) --
//!     `GuestMemoryObject::unmap_4k` cleared the EPT/NPT leaf but
//!     issued no context-scoped invalidation: a CPU that ever ran
//!     the guest kept the cached GPA->HPA translation until an
//!     unrelated flush (`flush_retired_invept` is retire-only --
//!     pinned verbatim by the w25-ept-fixes family, untouched).
//!     The Vmx arm now runs `live_mutation_invept_gate` BEFORE the
//!     PTE write (a remote run-CPU in `flush_cpu_mask`, or a part
//!     lacking both INVEPT cap bits, refuses the whole unmap
//!     fail-closed -- the same transient Err class as the
//!     interior-split refusal) and issues `flush_live_invept`'s
//!     single-context INVEPT on the live EPTP after the write.
//!     The install funnel `backend_map_range` gates + flushes
//!     identically -- a fresh mapping under a stale cached
//!     translation resolves wrong the same way. The run-CPU history
//!     (`record_run_cpu` -> `flush_cpu_mask`) already exists; the
//!     gate consumes it. SVM: the NPT equivalent is the per-VMRUN
//!     `TLB_CONTROL = 0x3` guest-ASID flush vm.rs programs on every
//!     entry -- verified covering live unmaps; the residual
//!     (mid-run remote vCPU) and the EPT/NPT asymmetry are
//!     documented on `Npt::unmap_4k` / `unmap_leaf`.
//!
//!   F-VMX-02 (P1, illegal EFER composition) --
//!     `emulate_cr0_write` derived LMA from CR0.PG alone; a
//!     legacy-mode guest (LME=0) paging on composed the
//!     architecturally illegal LMA=1/LME=0 state
//!     `sync_ia32e_entry_bit` propagated into the entry controls.
//!     LMA is now `CR0.PG && EFER.LME` -- the same conjunction
//!     `sreg_effective` runs at the EFER door; clearing PG still
//!     clears LMA. The w21-efer-door corr pin's tripwire
//!     (`!body.contains("EFER_LME")`) fired as designed; its bound
//!     is re-aimed to the fixed shape.
//!
//! Scope: kernel/src bytes limited to arch/x86_64/vmx.rs (Ept live
//! gate+issue pair, the second cap bit field, emulate_cr0_write) +
//! arch/x86_64/svm.rs (NPT removal doc, the TLB_CONTROL
//! equivalent) + vm.rs (the unmap_4k / backend_map_range Vmx arms)
//! -- the dispatch's grant. Everything else is records/test-domain:
//! this pin file, the w21-efer-door re-aim, the lane doc + sidecar
//! + gate logs, lib.rs x3 admits, TRACK-U END row, .gitignore
//! negations.
//!
//! Lane doc `docs/tracku/W25_VMX_EPT.md`; sidecar
//! `kernel/logs/solo-integration/w25-vmx-ept.cmd.txt`; gate logs
//! `kernel/logs/w25-vmx-ept/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_vmx_ept.rs";
    /// The lane's own content head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "PENDING_UNTIL_CONTENT_COMMIT";
    const BASE: &str = "21eaac25e";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const CORR_EFER: &str = "kernel/tests/r01a-host/src/r_corr_w21_efer_door.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_VMX_EPT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-vmx-ept.cmd.txt";
    const MARK: &str = "vmx-ept";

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

    /// `needle`'s brace-balanced body inside `text` (handles nested
    /// fn bodies -- the `\n}\n` idiom undershoots inside impls).
    fn body(text: &str, needle: &str) -> String {
        let start = text
            .find(needle)
            .unwrap_or_else(|| panic!("{needle} missing"));
        let brace = start + text[start..].find('{').unwrap();
        let mut depth = 0;
        for (i, c) in text[brace..].char_indices() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    return text[start..brace + i + 1].into();
                }
            }
        }
        panic!("unclosed body for {needle}")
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

    /// `git diff --name-only BASE..LANE_HEAD -- <paths...>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        assert_ne!(LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT");
        let range = format!("{BASE}..{LANE_HEAD}");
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

    // === F-VMX-01 (VMX): a live-map removal gates before the write
    //        and issues the single-context INVEPT on the live EPTP
    //        after it.

    /// `unmap_4k`'s Vmx arm loads the recorded run-CPU mask, runs
    /// the deliverability gate BEFORE either leaf write (a refused
    /// unmap keeps the mapping intact), and flushes the live EPTP
    /// after the write. The gate refusal maps through
    /// `invept_err_reason` so the typed VmxError lands as the
    /// documented transient InvalidMapping string.
    #[test]
    fn f_vmx_1_unmap_gates_then_flushes() {
        let vm = read_anchor(VM_RS);
        let unmap = body(&vm, "pub fn unmap_4k(&mut self, gpa: u64)");
        let mask = pos(&unmap, "self.flush_cpu_mask.load(Ordering::Acquire)");
        let gate = pos(&unmap, "ept.live_mutation_invept_gate(mask)");
        let u4k = pos(&unmap, "ept.unmap_4k(gpa)");
        let uleaf = pos(&unmap, "ept.unmap_leaf(gpa)");
        let flush = pos(&unmap, "ept.flush_live_invept(mask)");
        assert!(
            mask < gate && gate < u4k && gate < uleaf && u4k < flush && uleaf < flush,
            "unmap ordering wrong: mask -> gate -> write -> live INVEPT"
        );
        assert!(
            unmap.contains("VmmError::InvalidMapping(ept.invept_err_reason(err))"),
            "the gate refusal lost the typed-reason flatten"
        );
        // The Svm arm issues no invept call -- its equivalent is the
        // entry-time ASID flush (see f_vmx_1_svm_entry_flush_covers).
        let svm_arm = &unmap[pos(&unmap, "GmemBackendState::Svm { npt }")..];
        assert!(!svm_arm.contains("invept"), "Svm arm grew an INVEPT leg");
    }

    /// `backend_map_range`'s Vmx arm runs the same gate BEFORE the
    /// walk (an undeliverable set refuses the install with no PTE
    /// written) and flushes only when the walk committed -- a
    /// failed install never issues an INVEPT. Exactly two gate +
    /// two issue sites exist in vm.rs (this arm and unmap_4k's).
    #[test]
    fn f_vmx_1_install_gated_then_flushed() {
        let vm = read_anchor(VM_RS);
        let walk = body(&vm, "fn backend_map_range(");
        let mask = pos(&walk, "self.flush_cpu_mask.load(Ordering::Acquire)");
        let gate = pos(&walk, "ept.live_mutation_invept_gate(mask)");
        let install4k = pos(&walk, "ept.map_range_4k(");
        let install_leaf = pos(&walk, "ept.map_leaf(");
        let flush = pos(&walk, "ept.flush_live_invept(mask)");
        assert!(
            mask < gate && gate < install4k && gate < install_leaf,
            "map ordering wrong: the gate must precede the walk"
        );
        assert!(
            walk.contains("if installed.is_ok()") && install4k < flush && install_leaf < flush,
            "the live INVEPT must run only on a committed install"
        );
        assert_eq!(
            vm.matches("ept.live_mutation_invept_gate(mask)").count(),
            2,
            "the gate wandered outside the two Vmx arms"
        );
        assert_eq!(
            vm.matches("ept.flush_live_invept(mask)").count(),
            2,
            "the issue call wandered outside the two Vmx arms"
        );
        // The retired-root teardown flush is untouched (its body is
        // verbatim-pinned by the w25-ept-fixes family).
        assert!(vm.contains("ept.flush_retired_invept(mask)"));
        // The run-CPU history the gate consumes still lands at every
        // run() entry.
        assert!(vm.contains("gmem.flush_cpu_mask.fetch_or(1u64 << cpu, Ordering::Release);"));
    }

    /// vmx.rs: the gate walks the recorded mask -- a remote run-CPU
    /// refuses `InveptUndeliverable` before the capability check; a
    /// nonzero mask on a part lacking BOTH INVEPT bits refuses
    /// `MissingEptCapability`; `mask == 0` needs no capability and
    /// issues nothing. `flush_live_invept` re-gates and issues the
    /// single-context INVEPT on `self.eptp` only inside the mask
    /// arm. `Ept` carries the bit-25 field the probe decodes.
    #[test]
    fn f_vmx_1_gate_and_issue_fail_closed() {
        let vmx = read_anchor(VMX_RS);
        let gate = body(&vmx, "fn live_mutation_invept_gate");
        let remote = pos(&gate, "cpu != local");
        let refuse_remote = pos(&gate, "Err(VmxError::InveptUndeliverable(");
        let cap = pos(
            &gate,
            "if mask != 0 && !(self.invept_supported && self.invept_single_context)",
        );
        let refuse_cap = pos(&gate, "Err(VmxError::MissingEptCapability(");
        assert!(
            remote < refuse_remote && refuse_remote < cap && cap < refuse_cap,
            "gate order wrong: remote walk -> both-bits capability refusal"
        );
        let flush = body(&vmx, "fn flush_live_invept");
        let regate = pos(&flush, "self.live_mutation_invept_gate(mask)?");
        let mask_arm = pos(&flush, "if mask != 0 {");
        let issue = pos(&flush, "unsafe { invept_single_context(self.eptp) }");
        assert!(
            regate < mask_arm && mask_arm < issue,
            "flush order wrong: re-gate -> mask arm -> issue"
        );
        // Ept records the bit-25 field from the probed caps.
        let ept = body(&vmx, "struct Ept {");
        assert!(
            ept.contains("invept_supported: bool,") && ept.contains("invept_single_context: bool,"),
            "Ept does not carry both capability fields"
        );
        assert!(
            vmx.contains("invept_single_context: caps.invept_single_context,"),
            "Ept::new does not wire the bit-25 field"
        );
    }

    /// SVM: the NPT equivalent of the live INVEPT is the per-VMRUN
    /// `TLB_CONTROL = 0x3` guest-ASID flush the run arm programs on
    /// EVERY entry -- before the guest next runs, its cached
    /// NPT-derived translations are dropped. The NPT removal ops
    /// document the coverage and the mid-run remote-vCPU residual.
    #[test]
    fn f_vmx_1_svm_entry_flush_covers() {
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("vmcb.set_tlb_control(0x3)"),
            "the per-entry ASID flush is gone"
        );
        let svm = read_anchor(SVM_RS);
        assert!(
            svm.contains("F-VMX-01") && svm.contains("TLB_CONTROL = 0x3"),
            "the NPT removal ops lost the equivalence doc"
        );
        assert!(
            svm.contains("the per-VMRUN `TLB_CONTROL = 0x3` guest-ASID flush"),
            "unmap_4k's NPT-equivalent note missing"
        );
        assert!(
            svm.contains("mid-run") || svm.contains("in-flight window"),
            "the remote-vCPU residual is undocumented"
        );
    }

    // === F-VMX-02: LMA is the hardware conjunction LME && PG.

    /// `emulate_cr0_write` sets `EFER_LMA` only under
    /// `CR0.PG && EFER.LME` -- a legacy-mode guest (LME=0) paging on
    /// no longer composes the illegal LMA=1/LME=0 state; clearing PG
    /// still clears LMA. The PG-alone derivation is gone, and the
    /// w21-efer-door corr pin's tripwire is re-aimed at the fixed
    /// shape (its own fail text named this lane's remedy).
    #[test]
    fn f_vmx_2_lma_requires_lme() {
        let vmx = read_anchor(VMX_RS);
        let emu = body(&vmx, "pub(crate) fn emulate_cr0_write(");
        let conjunct = pos(&emu, "value & CR0_PG != 0 && efer & EFER_LME != 0");
        let set = pos(&emu, "efer |= EFER_LMA;");
        let clear = pos(&emu, "efer &= !EFER_LMA;");
        let sync = pos(&emu, "sync_ia32e_entry_bit(efer)");
        assert!(
            conjunct < set && set < clear && clear < sync,
            "the LMA arm order changed"
        );
        assert!(
            !emu.contains("if value & CR0_PG != 0 {"),
            "the PG-alone LMA derivation survives"
        );
        // The corr pin's re-aimed bound asserts the same conjunct.
        let corr = read_anchor(CORR_EFER);
        assert!(
            corr.contains("efer & EFER_LME != 0"),
            "r_corr_w21_efer_door was not re-aimed at the fix"
        );
    }

    /// Behavioral: the host-mounted funnel still serves the model
    /// backend end to end under the fix -- map, unmap, and remap a
    /// `ModelOnly` GuestMemory and the tracker stays coherent (the
    /// invalidation legs are VMX-arm-internal, never reached by the
    /// model backend).
    #[test]
    fn f_vmx_model_funnel_coherent() {
        use crate::mm::address::PhysAddr;
        use crate::vm::{GmemBackendState, GuestMemoryObject};
        use core::sync::atomic::AtomicU64;

        let mut gmem = GuestMemoryObject {
            vm_id: 7,
            mappings: heapless::Vec::new(),
            flush_cpu_mask: AtomicU64::new(0),
            backend_state: GmemBackendState::ModelOnly,
        };
        gmem.map_range(0x2_0000, PhysAddr::new(0x40_0000), 4, 0x3)
            .expect("model map");
        assert_eq!(gmem.mappings.len(), 1);
        // One-page removal head-shrinks the 4-page interval --
        // leaf-granule semantics the tracker must keep coherent.
        gmem.unmap_4k(0x2_0000).expect("model unmap");
        assert_eq!(gmem.mappings.len(), 1);
        assert_eq!(gmem.mappings[0].gpa_base, 0x2_1000);
        assert_eq!(gmem.mappings[0].len_pages, 3);
        // Clearing the remaining leaves empties the tracker, and a
        // remap still serves afterwards.
        for g in [0x2_1000, 0x2_2000, 0x2_3000] {
            gmem.unmap_4k(g).expect("model unmap rest");
        }
        assert!(gmem.mappings.is_empty(), "the leaf clear did not retract");
        gmem.map_range(0x2_0000, PhysAddr::new(0x50_0000), 2, 0x3)
            .expect("model remap");
        assert_eq!(gmem.mappings.len(), 1);
        assert_eq!(gmem.mappings[0].hpa_base, 0x50_0000);
    }

    // === Lane bookkeeping: scope guard, TRACK-U END row, lib.rs x3
    //        admits, lane doc + sidecar, authored surfaces US-ASCII.

    /// kernel/src bytes are limited to the three granted surfaces;
    /// zero production bytes elsewhere; the only test-crate source
    /// touched beyond this file is the designed w21-efer-door
    /// re-aim; every authored file sits on declared surfaces.
    #[test]
    fn fix_scope_defect_sites_only() {
        let mut ksrc = diff_names(&["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![SVM_RS.to_string(), VMX_RS.to_string(), VM_RS.to_string(),],
            "kernel/src delta beyond the granted surfaces: {ksrc:?}"
        );
        // Zero production bytes outside kernel/src.
        for dir in ["shared", "libveridian", "init", "pm", "tools", "vmm_smoke"] {
            let names = diff_names(&[dir]);
            assert!(names.is_empty(), "lane authored {dir} bytes: {names:?}");
        }
        // The TRACKER delta adds only this lane's END row.
        let range = format!("{BASE}..{LANE_HEAD}");
        for l in git(&["diff", "-U0", range.as_str(), "--", TRACKER]).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| w25-vmx-ept |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            VMX_RS,
            SVM_RS,
            VM_RS,
            TRACKER,
            LIB_RS,
            SELF_RS,
            CORR_EFER,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
        ];
        for f in diff_names(&["."]) {
            if f.starts_with("kernel/logs/w25-vmx-ept/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    #[test]
    fn fix_bookkeeping() {
        assert_ne!(LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-vmx-ept |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "w25-vmx-ept");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_vmx_ept;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_fix_vmx_ept;"), "lane decl absent");
        assert!(lib.contains("\"r_fix_vmx_ept\""), "MODS admit");
        assert!(lib.contains("\"| w25-vmx-ept |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_sched_idle" < "r_fix_vmx_ept" <
        // "r_fix_w25_dma_record".
        let mine = line_idx(&lib, "\"r_fix_vmx_ept\"");
        let prev = line_idx(&lib, "\"r_fix_sched_idle\"");
        let next = line_idx(&lib, "\"r_fix_w25_dma_record\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| w25-vmm-atomicity |" <
        // "| w25-vmx-ept |" < "| w25-xattr |".
        let my_row = line_idx(&lib, "\"| w25-vmx-ept |\"");
        let prev_row = line_idx(&lib, "\"| w25-vmm-atomicity |\"");
        let next_row = line_idx(&lib, "\"| w25-xattr |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in ["F-VMX-01", "F-VMX-02", MARK] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        for path in [SELF_RS, CORR_EFER, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_vmx_ept") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
