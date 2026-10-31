//! Pins for lane `rev-w19-reset-trampoline` -- the hostile
//! independent review of `feat/w19-reset-trampoline` (PR #254,
//! merged at `6d26ad891d3024897f34b84e08afa9bd8190abcb`; report
//! `kernel/logs/rev-w19-reset-trampoline/REVIEW-W19-RESET-TRAMPOLINE.md`,
//! verdict **REVISE** -- 0c/1M/2m/1n). Every claim re-derived from
//! source, the committed artifacts, the inject door in
//! `kernel/src/arch/x86_64/vmxrun.rs`, and the Intel SDM
//! event-delivery / VM-entry rules, independently of the impl
//! lane's own `r_w19_reset_trampoline` table.
//!
//!   * canonical log re-derived -- 55,549 lines, sha256
//!     4051d3c783e060162eb073b1841b64b43bea43ea08605d5573d2667e36
//!     364e25, the wedge census + `v=0xe -> triple` + `w17r reset
//!     req triple` + `commit n=1` + second-boot `v=0xd` triples +
//!     `w19 bound: triple past reset door` + `w4 run done:
//!     exits=8997` + `w17r done: reqs=2 ... triple=2 commit=2`
//!     tail, all verbatim; zero `-> inj` and zero
//!     `vm_instruction_error` lines.
//!   * root cause re-derived SOUND -- IDTR.base
//!     0xfffffe0000000000 truncates to eff=0 under non-LMA
//!     delivery, so the stale "IDT" is the real-mode IVT: every
//!     gate's synthetic present bit reads clear, the full
//!     escalation ladder fails, and `-> triple` is the correct
//!     composed verdict (the census's `ok` is a translation
//!     verdict only -- presence is the unprinted half).
//!   * triple latch re-derived SOUND -- the Triple arm rides the
//!     w17r door verbatim (`w17r_reqs/w17r_triple/w17r_pending`,
//!     `w17r reset req triple @exits=`, `W17R_MAX_RESETS = 2`,
//!     `w19 bound: triple past reset door` past the cap).
//!   * scope verified -- the merge pair touches only the
//!     whitelisted lane files; zero kernel/src + shared bytes;
//!     `vm_inject_interrupt(vm_cptr, vec8)` and `w16 inj`/`w16
//!     ref` shapes preserved verbatim; vec 8 reachable (bitmap
//!     `0x100`).
//!   * F-W19RT-REV-1 (M) -- the escalated `Inject(11|13|14)`
//!     stage is entry-invalid under PE=1: the door pairs an error
//!     code only when `reported_exception`'s vector matches the
//!     injected vector, so a synthesized vector carries bit 11 =
//!     0 -- which SDM 26.2.1.3 requires to be 1 whenever PE=1 or
//!     UG=0. The committed w16 evidence (`ii=0x8000030e` ->
//!     `vm_instruction_error=0x7` -> `w4 vcpu_run FAILED`) shows
//!     the failure aborts the whole run un-named. Corrected
//!     state: the stage pairs a code, is demoted to a bound, or
//!     is gated out of PE=1.
//!   * F-W19RT-REV-2 (m) -- "#DF cannot be expressed via
//!     VM-entry intr-info" is wrong: SDM 24.8.3 prescribes the
//!     encoding and the door produces it whenever
//!     `reported_exception` pairs (8, code) -- exactly the
//!     reachable `Inject(8)` arm. The impl pin's
//!     `!contains("vm_inject_interrupt(vm_cptr, 8)")` is cosmetic
//!     (`inj_vec == 8` rides the vec8 branch). Corrected state:
//!     the vec-8 arm is gated on pairing/PE or the claim narrows
//!     to "unsynthesizable for a vec!=8 cascade".
//!   * F-W19RT-REV-3 (m) -- real-mode (PE=0) delivery is
//!     mis-modeled: `gate_size` is 8 for all non-LMA (real mode
//!     uses 4-byte IVT far pointers, no present bit), and the
//!     bit-11 pairing rule inverts (PE=0 requires bit 11 = 0).
//!     Corrected state: PE-aware gate sizing + IVT semantics, or
//!     the PE=0 exclusion named as a bound.
//!   * F-W19RT-REV-4 (n) -- census `:ok` means "translates", not
//!     "present"; `W19Walk::Hole -> Ok` can re-wedge the storm
//!     class un-named; lib.rs END decl names
//!     `w19_deliver_vector` vs `w19_deliver_verdict`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LOG: &str = "kernel/logs/w19-reset-trampoline/carrier-release.host-smp1-m768.log";
    const W16_LOG: &str = "kernel/logs/w16-pf-delivery/carrier-release.host-smp1-m768.pfprobe.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const IMPL_DOC: &str = "docs/tracku/W19_RESET_TRAMPOLINE.md";
    const REVIEW_DOC: &str = "kernel/logs/rev-w19-reset-trampoline/REVIEW-W19-RESET-TRAMPOLINE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w19-reset-trampoline.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Slice out a function's source region between two `fn`
    /// signature openers (review-side text probe; the second needle
    /// bounds the region).
    fn fn_region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text.find(start).expect("start needle missing");
        let b = text[a + start.len()..]
            .find(end)
            .expect("end needle missing")
            + a
            + start.len();
        &text[a..b]
    }

    // === A. Green re-derivations (assert current truth) ===

    /// The committed carrier log: size + sha256 + the evidence
    /// chain the whole lane hangs on, all verbatim.
    #[test]
    fn canonical_log_rederived() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 55549, "canonical log line count");
        let out = Command::new("sha256sum")
            .arg(anchor_path(LOG))
            .output()
            .expect("sha256sum runs");
        let sum = String::from_utf8_lossy(&out.stdout);
        assert!(
            sum.starts_with("4051d3c783e060162eb073b1841b64b43bea43ea08605d5573d2667e36364e25"),
            "canonical sha256 drifted: {sum}"
        );
        for needle in [
            "w19 wedge: rip=0x9a03b cr0=0x80050033 cr3=0x9c000 cr4=0x1126f0 efer=0x0 cs=0x8@0x0+0xffffffff",
            "w19 wedge: rip-walk=np",
            "w19 wedge: idt=0xfffffe0000000000+0xfff eff=0x0 gate8=0x40:ok",
            "gate14=0x70:ok",
            "w19 dlvry v=0xe -> triple",
            "w17r reset req triple @exits=8979",
            "commit n=1",
            "re-authored: flat-32 entry",
            "w4 exception vector=0xd rip=0x1000fd",
            "w19 bound: triple past reset door",
            "w4 run done: exits=8997 guest_bytes=3045",
            "w17r done: reqs=2 kbd=0 cf9=0 triple=2 commit=2 defer=0 pending=0",
        ] {
            assert!(log.contains(needle), "canonical missing {needle}");
        }
        assert!(
            log.matches("dlvry v=0xd").count() >= 2,
            "second-boot #GP triples missing"
        );
        // No escalated inject ever fired on this carrier, and no
        // entry-invalid was hit post-fix -- the middle stage is
        // unexercised evidence-wise (F-1).
        assert_eq!(
            log.matches(" -> inj").count(),
            0,
            "an escalated inject line appeared"
        );
        assert!(
            !log.contains("vm_instruction_error"),
            "entry-invalid surfaced post-fix"
        );
    }

    /// C-1/C-2: the wedge census fields and the cascade structure
    /// are the claimed shapes -- four paging modes in the walk,
    /// mode-truncated IDT base, present-bit gate verdicts, and the
    /// vec -> fault_vec -> gate8 cascade order.
    #[test]
    fn cascade_structure_rederived() {
        let leg = read_anchor(LEG_RS);
        let walk = fn_region(&leg, "fn w19_walk3(", "enum W19Gate");
        for needle in [
            "cr0 & 0x8000_0000 == 0",
            "efer & 0x400 != 0",
            "cr4 & 0x20 != 0",
            "cr3 & !0x1F",
            "& 0x80",
        ] {
            assert!(walk.contains(needle), "walk missing {needle}");
        }
        let block = fn_region(&leg, "fn w19_gate_state(", "fn w19_dump_walk(");
        for needle in [
            "off + gate_size - 1 > idt_limit",
            "idt_base & 0xFFFF_FFFF",
            "lo & (1 << 47) == 0",
            "W19Walk::Hole => return W19Gate::Ok",
            "W19Gate::BeyondLimit",
            "W19Gate::Unmapped",
            "W19Gate::NotPresent",
            "W19Gate::Ok => return W19Dlvry::Inject(vec)",
            "W19Gate::BeyondLimit => 13u8",
            "W19Gate::Unmapped => 14u8",
            "W19Gate::NotPresent => 11u8",
            "if vec == 8",
            "W19Gate::Ok => W19Dlvry::BoundDf",
            "_ => W19Dlvry::Triple",
            "efer & 0x400 != 0",
        ] {
            assert!(block.contains(needle), "cascade missing {needle}");
        }
        let arm = fn_region(
            &leg,
            "let inj_vec = match w19_deliver_verdict",
            "let inj_ok",
        );
        for needle in [
            "w19_deliver_verdict(&gmap, vcpu_cptr, vec8)",
            "w19 dlvry v=",
            " -> inj v=",
            " -> triple",
            "w17r reset req triple @exits=",
            "w19 bound: triple past reset door",
            "w19 bound: gate8 ok,",
            "w19_wedge_census(&gmap, vcpu_cptr)",
        ] {
            assert!(arm.contains(needle), "arm missing {needle}");
        }
    }

    /// C-3/C-6: the triple latch rides the w17r door verbatim and
    /// the pinned sibling shapes are preserved; vec 8 is reachable
    /// (exception bitmap bit 8 armed) and the door's bit-11
    /// pairing semantics are untouched.
    #[test]
    fn latch_door_and_sibling_shapes_rederived() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W17R_MAX_RESETS",
            "w17r_commit < W17R_MAX_RESETS",
            "w17r_reqs += 1",
            "w17r_triple += 1",
            "w17r_pending = true",
            "vm_inject_interrupt(vm_cptr, vec8)",
            "w16 inj v=0xe",
            "w16 ref v=0xe",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
        let vmxrun = read_anchor(VMXRUN_RS);
        for needle in ["reported_exception", "code.is_some()"] {
            assert!(vmxrun.contains(needle), "inject door missing {needle}");
        }
        let vmx = read_anchor(VMX_RS);
        let bmp = fn_region(&vmx, "W9_DEADLY_EXCEPTION_BITMAP", ";");
        assert!(bmp.contains("0x100"), "bitmap lost vec-8 arming");
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("reported_exception"),
            "reported_exception plumbing missing"
        );
    }

    /// C-4: the w16 pfprobe artifact holds the verbatim
    /// entry-invalid evidence the F-1 re-derivation relies on --
    /// an unpaired vec-14 inject (bit 11 = 0) refused at VM-entry,
    /// aborting the run.
    #[test]
    fn w16_entry_invalid_evidence_verbatim() {
        let log = read_anchor(W16_LOG);
        for needle in [
            "w16 del vec=0xe ty=3",
            "vm_instruction_error=0x7",
            "ii=0x8000030e",
            "w4 vcpu_run FAILED",
        ] {
            assert!(log.contains(needle), "w16 evidence missing {needle}");
        }
    }

    /// C-5: the subject lane's merge pair touches only the
    /// whitelisted lane files -- zero kernel/src, shared, tools
    /// bytes -- and the cascade machinery is test-domain only.
    #[test]
    fn scope_zero_production_bytes() {
        let root = repo_root();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "diff",
                "--name-only",
                "6d26ad891d3024897f34b84e08afa9bd8190abcb^1",
                "6d26ad891d3024897f34b84e08afa9bd8190abcb",
            ])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "subject merge diff runs");
        let names = String::from_utf8_lossy(&diff.stdout);
        const ALLOWED: &[&str] = &[
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W19_RESET_TRAMPOLINE.md",
            "kernel/logs/solo-integration/w19-reset-trampoline.cmd.txt",
            "kernel/logs/w19-reset-trampoline/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w19-reset-trampoline/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w19_reset_trampoline.rs",
            "vmm_smoke/src/linux_leg.rs",
        ];
        for line in names.lines() {
            assert!(
                ALLOWED.contains(&line),
                "subject merge touched a non-lane file: {line}"
            );
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")),
                "subject merge touched production: {line}"
            );
        }
        // The cascade machinery is test-domain only: its tokens
        // must not appear under kernel/src or shared.
        for top in ["kernel/src", "shared"] {
            let dir = root.join(top);
            if !dir.is_dir() {
                continue;
            }
            let mut stack = vec![dir];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d).expect("dir unreadable") {
                    let p = e.unwrap().path();
                    if p.is_dir() {
                        stack.push(p);
                        continue;
                    }
                    if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                        continue;
                    }
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    for needle in [
                        "w19_deliver_verdict",
                        "w19_gate_state",
                        "w19_walk3",
                        "W19Dlvry",
                        "w19_wedge_census",
                    ] {
                        assert!(
                            !bytes.windows(needle.len()).any(|w| w == needle.as_bytes()),
                            "{top} carries cascade bytes: {:?}",
                            p
                        );
                    }
                }
            }
        }
        let leg = read_anchor(LEG_RS);
        for needle in [
            "fn w19_deliver_verdict(",
            "fn w19_gate_state(",
            "fn w19_walk3(",
        ] {
            assert!(leg.contains(needle), "cascade machinery absent: {needle}");
        }
    }

    /// C-7: both named bounds are honest -- the reset-door bound is
    /// a real terminal in the committed log, the DF-door bound is a
    /// named mechanism gap for the vec!=8 cascade.
    #[test]
    fn named_bounds_verbatim() {
        let doc = read_anchor(IMPL_DOC);
        for needle in [
            "w19 bound: triple past reset door",
            "w19 bound: gate8 ok, no DF door",
        ] {
            assert!(doc.contains(needle), "impl doc missing bound {needle}");
        }
        let log = read_anchor(LOG);
        assert!(
            log.contains("w19 bound: triple past reset door"),
            "reset-door bound missing from carrier"
        );
    }

    // === B. Expected-red defect pins (assert the CORRECT state) ===

    /// F-W19RT-REV-1 (M): an escalated `Inject(11|13|14)` is a
    /// synthesized vector -- the door cannot pair an error code
    /// for it (`reported_exception` matches by vector, the leg
    /// API carries no code), so bit 11 = 0 while SDM 26.2.1.3
    /// requires 1 for code-carrying vectors whenever PE=1 or
    /// UG=0. In the lane's own scope mode (protected/compat) the
    /// staged inject fails the NEXT VM-entry and aborts the whole
    /// run at `w4 vcpu_run FAILED` -- the committed w16 log shows
    /// exactly this failure class. Corrected state: the escalated
    /// path pairs a code, is gated out of PE=1, is demoted to a
    /// named bound, or the impl doc names the bound verbatim.
    #[test]
    fn defect_m_w19rt_rev1_escalated_inject_unpaired_code() {
        let leg = read_anchor(LEG_RS);
        let block = fn_region(&leg, "fn w19_gate_state(", "fn w19_dump_walk(");
        let arm = fn_region(
            &leg,
            "let inj_vec = match w19_deliver_verdict",
            "let inj_ok",
        );
        let doc = read_anchor(IMPL_DOC);
        // Still unpaired: verdict still emits Inject(fault_vec)
        // AND no code-carrying door call exists in the arm AND no
        // PE-aware gate narrows the stage.
        let still_unpaired = block.contains("Inject(fault_vec)")
            && !arm.contains("code")
            && !block.contains("cr0 & 1")
            && !block.contains("cr0 & 0x1");
        let doc_names = doc.contains("bit 11") || doc.contains("error code");
        assert!(
            !still_unpaired || doc_names,
            "F-W19RT-REV-1: the escalated-inject stage still hands \
             an unpaired code-carrying vector to VM-entry under \
             PE=1 -- entry-invalid, run-aborting"
        );
    }

    /// F-W19RT-REV-2 (m): "#DF cannot be expressed via VM-entry
    /// intr-info" is wrong -- SDM 24.8.3 prescribes the encoding
    /// and the door produces it whenever `reported_exception`
    /// pairs (8, code); `Inject(8)` is reachable at the vec-gate
    /// Ok arm, unpaired vec-8 reflects abort the run, and the
    /// `no DF door` bound never names the vec-8 case. Corrected
    /// state: the vec-8 arm is gated on the pairing (or PE), the
    /// cascade triples vec 8 unconditionally, or the doc claim
    /// narrows to the real constraint (unsynthesizable for a
    /// vec!=8 cascade).
    #[test]
    fn defect_m_w19rt_rev2_df_door_claim_overbroad() {
        let leg = read_anchor(LEG_RS);
        let block = fn_region(&leg, "fn w19_gate_state(", "fn w19_dump_walk(");
        let arm = fn_region(
            &leg,
            "let inj_vec = match w19_deliver_verdict",
            "let inj_ok",
        );
        let doc = read_anchor(IMPL_DOC);
        let vec8_pos = block.find("if vec == 8");
        let ok_inject_pos = block.find("W19Gate::Ok => return W19Dlvry::Inject(vec)");
        // Gated: the vec==8 check precedes the Ok early-return, or
        // the arm/verdict probes the pairing itself.
        let gated = match (vec8_pos, ok_inject_pos) {
            (Some(a), Some(b)) => a < b,
            _ => true,
        };
        let probed = arm.contains("reported") || block.contains("reported");
        let doc_corrected = doc.contains("synthes") || doc.contains("paired");
        assert!(
            gated || probed || doc_corrected,
            "F-W19RT-REV-2: the vec-8 reflect still reaches \
             Inject(8) un-gated while the docs claim #DF is \
             inexpressible -- the real constraint is the \
             (8, code) pairing"
        );
    }

    /// F-W19RT-REV-3 (m): real-mode (CR0.PE=0) event delivery is
    /// mis-modeled end to end -- `gate_size` is 8 for all non-LMA
    /// while real mode uses 4-byte IVT far pointers at `vec * 4`
    /// with no present bit, and the bit-11 pairing requirement
    /// inverts for PE=0. A trapped real-mode exception gets wrong
    /// gate addresses and random verdicts. Corrected state:
    /// PE-aware gate sizing plus IVT semantics, or the PE=0
    /// exclusion named as a bound.
    #[test]
    fn defect_m_w19rt_rev3_real_mode_ivt_unmodeled() {
        let leg = read_anchor(LEG_RS);
        let block = fn_region(&leg, "fn w19_gate_state(", "fn w19_dump_walk(");
        let doc = read_anchor(IMPL_DOC);
        let pe_aware = block.contains("cr0 & 1")
            || block.contains("cr0 & 0x1")
            || block.contains("4u64")
            || block.to_lowercase().contains("ivt");
        let doc_names = doc.contains("IVT") || doc.contains("4-byte") || doc.contains("PE=0");
        assert!(
            pe_aware || doc_names,
            "F-W19RT-REV-3: gate_size is still 8 for real mode -- \
             IVT entries are 4-byte far pointers with no present \
             bit; every real-mode gate verdict is miscomputed"
        );
    }

    /// F-W19RT-REV-4 (n): the census's `:ok` is a translation
    /// verdict only (presence is unprinted, so the canonical
    /// `gate14=0x70:ok` beside `v=0xe -> triple` reads as a
    /// contradiction); `W19Walk::Hole -> Ok` can re-wedge the
    /// storm class without a named residual; and the lib.rs END
    /// decl names `w19_deliver_vector` vs `w19_deliver_verdict`.
    /// Corrected state: the census surfaces presence (or the gate
    /// verdict), the doc names the Hole residual, and the name
    /// drift is fixed.
    #[test]
    fn defect_n_w19rt_rev4_census_presence_and_hole_bound() {
        let leg = read_anchor(LEG_RS);
        let census = fn_region(&leg, "fn w19_wedge_census(", "enum Mmio");
        let doc = read_anchor(IMPL_DOC);
        let lib = read_anchor(LIB);
        let presence_printed = census.contains("w19_gate_state") || census.contains("present");
        let hole_named = doc.contains("Hole") || doc.contains("re-wedge");
        let drift_fixed = !lib.contains("w19_deliver_vector");
        assert!(
            presence_printed && hole_named && drift_fixed,
            "F-W19RT-REV-4: census `ok` still hides the present-bit \
             half of the verdict, the Hole->Ok re-wedge residual is \
             un-named, or the lib.rs w19_deliver_vector drift \
             persists"
        );
    }

    /// Review-lane bookkeeping: doc US-ASCII + verdict + finding
    /// ids, TRACK-U row, lib.rs x3 admits, .gitignore negation,
    /// sidecar, successor-admit hatches, and this lane's own
    /// read-only scope in the working tree.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W19RT-REV-1",
            "F-W19RT-REV-2",
            "F-W19RT-REV-3",
            "F-W19RT-REV-4",
            "6d26ad891d3024897f34b84e08afa9bd8190abcb",
            "61aa64053692802713aa61eda8c3b5585450acb9",
            "4051d3c783e060162eb073b1841b64b43bea43ea08605d5573d2667e36364e25",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w19-reset-trampoline-rev |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w19_reset_trampoline\"",
            "\"| w19-reset-trampoline-rev |\"",
            "pub mod r_rev_w19_reset_trampoline;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["rev-w19-reset-trampoline", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w19-reset-trampoline/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_rev_w19_reset_trampoline;"));
        assert!(successor_admits("| w19-reset-trampoline-rev |"));
        // Read-only scope: the working tree must carry no
        // production byte modified relative to HEAD.
        let root = repo_root();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff", "--name-only", "HEAD"])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "working-tree diff runs");
        for line in String::from_utf8_lossy(&diff.stdout).lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")
                    || line.starts_with("vmm_smoke/")),
                "working tree carries a production byte: {line}"
            );
        }
    }
}
