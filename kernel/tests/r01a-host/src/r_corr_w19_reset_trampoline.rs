//! CORRECTIVE leg -- lane `corr-w19-reset-trampoline` closing all
//! four findings of the hostile review `rev-w19-reset-trampoline`
//! (verdict REVISE -- 0c/1M/2m/1n,
//! `kernel/logs/rev-w19-reset-trampoline/
//! REVIEW-W19-RESET-TRAMPOLINE.md`). The `defect_*_w19rt_rev*` pins
//! in kernel/tests/r01a-host/src/r_rev_w19_reset_trampoline.rs
//! assert the correct state and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). Every fix lands
//! inside `vmm_smoke/src/linux_leg.rs` (`w19_gate_state`,
//! `w19_deliver_verdict`, `w19_wedge_census`, the delivery arm) --
//! zero `kernel/src`/`shared`/`tools` bytes.
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W19RT-REV-1 (M) -- every inject the cascade emits is now
//!      gated on VM-entry legality: `carry(v)` -- for a
//!      code-carrying vector {8,10-14,17} the door must pair the
//!      reported exception's error code exactly under PE=1, and
//!      must not pair under PE=0+UG (SDM 26.2.1.3). The
//!      escalated `Inject(fault_vec)` stage fires only where
//!      legal (PE=0); under PE=1 it bounds and the cascade
//!      continues to the #DF stage instead of aborting the run
//!      at the next VM-entry (the w16 pfprobe abort class,
//!      `ii=0x8000030e` -> `vm_instruction_error=0x7`).
//!  F-W19RT-REV-2 (m) -- a reflected #DF IS expressible: SDM
//!      24.8.3 prescribes vec 8 / hw-exception / code 0, which
//!      the door produces for a paired (8, Some(0)) report. The
//!      vec==8 arm now reads gate 8 itself -- paired -> Inject(8),
//!      uncarryable -> BoundDoor, dead -> Triple. The real
//!      constraint is named: a *synthesized* #DF (vec!=8 cascade)
//!      carries no pairable code. The impl pin's proven-absent
//!      comment now says the literal is absent while the semantic
//!      inject rides the vec8 door verbatim.
//!  F-W19RT-REV-3 (m) -- `w19_gate_state` and the wedge census
//!      model real mode (CR0.PE=0) as the IVT it is: 4-byte far
//!      pointers at `vec * 4`, no present bit, the 4-byte-unit
//!      IDTR.limit -- and the inject side is PE-aware via
//!      `carry()`.
//!  F-W19RT-REV-4 (n) -- the census prints the gate verdict the
//!      cascade consumes (`present`/`notpres`/`blim`/`unmap`/
//!      `unproven` on a Hole) beside the translation verdict, the
//!      impl doc names the Hole -> Ok re-wedge residual, and
//!      lib.rs's `w19_deliver_vector` drift is corrected to
//!      `w19_deliver_verdict`.
//!
//! Corr doc `docs/tracku/CORR_W19_RESET_TRAMPOLINE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w19-reset-trampoline.cmd.txt`;
//! fresh carrier run `kernel/logs/corr-w19-reset-trampoline/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const IMPL_DOC: &str = "docs/tracku/W19_RESET_TRAMPOLINE.md";
    const REVIEW_DOC: &str = "kernel/logs/rev-w19-reset-trampoline/REVIEW-W19-RESET-TRAMPOLINE.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w19_reset_trampoline.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W19_RESET_TRAMPOLINE.md";
    const CORR_LOG: &str =
        "kernel/logs/corr-w19-reset-trampoline/carrier-release.host-smp1-m768.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w19-reset-trampoline.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w19_reset_trampoline.rs";
    const MARK: &str = "corr (w19-reset-trampoline";

    /// Slice out a function's source region between two markers
    /// (the second needle bounds the region).
    fn fn_region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text.find(start).expect("start needle missing");
        let b = text[a + start.len()..]
            .find(end)
            .expect("end needle missing")
            + a
            + start.len();
        &text[a..b]
    }

    // === F-W19RT-REV-1 (M): the escalated inject is carry-gated ===

    /// The bit-11 rule re-derived over the full quadrant table, not
    /// just grepped: `carry(v)` = not code-carrying OR
    /// (paired == PE), where `paired` = the injected vector equals
    /// the reported exception's vector AND the report carried a
    /// code. Driven over every (vector-class, pairing, PE) cell:
    /// a synthesized escalated vector is unpaired by construction
    /// (the door pairs by vector match only), so it is legal iff
    /// PE=0 -- under PE=1 the stage bounds and the cascade falls
    /// to the gate-8 stage, exactly the review's prescribed fix.
    #[test]
    fn corr_rev1_escalated_inject_carry_gated() {
        let leg = read_anchor(LEG_RS);
        let block = fn_region(&leg, "fn w19_gate_state(", "fn w19_dump_walk(");
        let arm = fn_region(
            &leg,
            "let inj_vec = match w19_deliver_verdict",
            "let inj_ok",
        );
        for needle in [
            "fn w19_code_carrying(",
            "matches!(v, 8 | 10..=14 | 17)",
            "let pe = cr0 & 1 != 0;",
            "err_code.is_some()",
            "&& carry(fault_vec)",
            "return W19Dlvry::Inject(fault_vec);",
        ] {
            assert!(block.contains(needle), "cascade lost {needle}");
        }
        // The arm hands the reported exception's code to the
        // verdict -- the pairing input the leg can predict.
        assert!(
            arm.contains("&gmap, vcpu_cptr, vec8, _err_code"),
            "arm lost the err_code argument"
        );

        // The pairing predicate, modeled exactly as the leg
        // computes it.
        const CODE_CARRYING: [u8; 7] = [8, 10, 11, 12, 13, 14, 17];
        fn code_carrying(v: u8) -> bool {
            matches!(v, 8 | 10..=14 | 17)
        }
        for v in CODE_CARRYING {
            assert!(code_carrying(v), "{v} must be code-carrying");
        }
        for v in [0u8, 1, 3, 6, 7, 9, 15, 16, 18, 19, 32] {
            assert!(!code_carrying(v), "{v} must not be");
        }
        fn carry(v: u8, reported: u8, code: Option<u64>, pe: bool) -> bool {
            !code_carrying(v) || (v == reported && code.is_some()) == pe
        }
        // The escalated stage's vectors are never the reported one:
        // unpaired code-carrying inject is legal iff PE=0+UG.
        assert!(!carry(13, 14, Some(0), true), "PE=1 unpaired 13 dies");
        assert!(carry(13, 14, Some(0), false), "PE=0 unpaired 13 lives");
        // The plain reflect: paired under PE=1 is legal (unchanged
        // canonical path); unpaired code-carrying is the w16 abort
        // class; paired under PE=0+UG is invalid (forced bit 11).
        assert!(carry(14, 14, Some(0), true), "paired #PF under PE=1");
        assert!(!carry(14, 14, None, true), "unpaired #PF under PE=1");
        assert!(!carry(14, 14, Some(0), false), "paired #PF under PE=0");
        assert!(carry(14, 14, None, false), "unpaired #PF under PE=0");
        // Non-code-carrying vectors never gate on pairing.
        assert!(carry(3, 3, None, true));
        assert!(carry(3, 14, None, false));

        // Source shape: the escalated inject fires only behind
        // `carry(fault_vec)` and its gate-Ok read.
        let esc = fn_region(&block, "// corr (F-W19RT-REV-1)", "match gate8 {");
        assert!(
            esc.contains("== W19Gate::Ok\n        && carry(fault_vec)"),
            "escalated stage not carry-gated"
        );
        // The door-bound verdict names the class and latches the
        // reset door rather than emitting the doomed inject.
        for needle in [
            "W19Dlvry::BoundDoor",
            " inject door cannot pair v=",
            "w17r reset req bound @exits=",
            "w19 bound: door past reset door",
        ] {
            assert!(leg.contains(needle), "door bound lost {needle}");
        }
    }

    // === F-W19RT-REV-2 (m): the #DF claim narrowed to synthesis ===

    /// The vec==8 arm re-derived: a *reflected* #DF pairs
    /// (8, Some(0)) and is entry-legal per SDM 24.8.3, so gate-8-Ok
    /// with the pair injects it; the real bounds are the unpaired
    /// (PE=1) and paired (PE=0+UG) cases. The ordering itself is
    /// the fix -- `if vec == 8` now precedes the pinned
    /// Ok-early-return arm so a vec-8 reflect can never ride the
    /// plain gate-Ok arm unexamined.
    #[test]
    fn corr_rev2_df_door_claim_narrowed() {
        let leg = read_anchor(LEG_RS);
        let block = fn_region(&leg, "fn w19_gate_state(", "fn w19_dump_walk(");
        let vec8_pos = block.find("if vec == 8").expect("vec-8 arm");
        let ok_inject_pos = block
            .find("W19Gate::Ok => return W19Dlvry::Inject(vec)")
            .expect("pinned Ok arm");
        assert!(
            vec8_pos < ok_inject_pos,
            "the vec-8 arm must gate before the plain Ok inject"
        );
        let vec8_arm = fn_region(&block, "if vec == 8 {", "};\n    }");
        for needle in [
            "W19Gate::Ok if carry(8) => W19Dlvry::Inject(8),",
            "W19Gate::Ok => W19Dlvry::BoundDoor,",
            "_ => W19Dlvry::Triple,",
        ] {
            assert!(vec8_arm.contains(needle), "vec-8 arm lost {needle}");
        }

        // The paired reflect reaches vec 8 through the door
        // verbatim -- `inj_vec == vec8` keeps the pinned
        // `vm_inject_interrupt(vm_cptr, vec8)` call.
        assert!(leg.contains("vm_inject_interrupt(vm_cptr, vec8)"));

        // The old proven-absent claim is narrowed in the impl pin:
        // the literal arg stays absent, the comment now says the
        // semantic inject is reachable.
        let impl_pin = read_anchor("kernel/tests/r01a-host/src/r_w19_reset_trampoline.rs");
        assert!(
            impl_pin.contains("literal-arg absence is cosmetic"),
            "impl pin still claims #DF is never injected"
        );

        // The doc names the real constraint (pair availability)
        // and keeps both bound literals verbatim.
        let doc = read_anchor(IMPL_DOC);
        for needle in [
            "synthesized",
            "paired",
            "w19 bound: gate8 ok, no DF door",
            "w19 bound: triple past reset door",
        ] {
            assert!(doc.contains(needle), "impl doc lost {needle}");
        }
    }

    // === F-W19RT-REV-3 (m): real mode is the IVT ===

    /// The PE=0 model re-derived: `gate_size` is 4 under
    /// CR0.PE=0 (4-byte far pointers at vec * 4), IDTR.limit
    /// bounds the 4-byte unit, and the present-bit read is
    /// skipped -- four readable bytes is the whole verdict.
    /// Driven over the size table: LMA 16, protected 8, real 4.
    /// The census reads the same geometry.
    #[test]
    fn corr_rev3_real_mode_ivt_modeled() {
        let leg = read_anchor(LEG_RS);
        let gate = fn_region(&leg, "fn w19_gate_state(", "enum W19Dlvry");
        for needle in [
            "} else if cr0 & 1 == 0 {",
            "4u64",
            "if cr0 & 1 == 0 {",
            "no present bit",
            "gmap.read(gpa, &mut e) == 4",
        ] {
            assert!(gate.contains(needle), "gate_state lost {needle}");
        }
        // The present-bit read must sit behind the PE=1 path only:
        // under PE=0 the function returns before `lo` is read.
        let real_pos = gate
            .find("if cr0 & 1 == 0 {\n        // IVT entry")
            .unwrap();
        let pres_pos = gate.find("lo & (1 << 47) == 0").unwrap();
        assert!(real_pos < pres_pos, "IVT path must precede P bit");

        // The gate-size model, driven: LMA -> 16, protected -> 8,
        // real -> 4.
        fn gate_size(efer: u64, cr0: u64) -> u64 {
            if efer & 0x400 != 0 {
                16u64
            } else if cr0 & 1 == 0 {
                4u64
            } else {
                8u64
            }
        }
        assert_eq!(gate_size(0x400, 0x8005_0033), 16);
        assert_eq!(gate_size(0, 0x8005_0033), 8);
        assert_eq!(gate_size(0, 0x6003_0030), 4);
        // vec * 4 under real mode: vec 8 sits at byte 0x20.
        assert_eq!(8u64 * gate_size(0, 0), 0x20);

        // The census uses the same sizing.
        let census = fn_region(&leg, "fn w19_wedge_census(", "enum Mmio");
        assert!(
            census.contains("} else if cr0 & 1 == 0 {"),
            "census gate_size not PE-aware"
        );
    }

    // === F-W19RT-REV-4 (n): census presence + named residual ===

    /// The census now prints the gate verdict the cascade consumes
    /// (`w19_gate_state` itself), not just the translation verdict
    /// -- and a Hole that maps to Ok reads `unproven`, not
    /// `present`, so the re-wedge residual is named at the source.
    /// The doc names the residual; lib.rs's name drift is fixed.
    #[test]
    fn corr_rev4_census_presence_named() {
        let leg = read_anchor(LEG_RS);
        let census = fn_region(&leg, "fn w19_wedge_census(", "enum Mmio");
        for needle in [
            "w19_gate_state(",
            "present",
            "unproven",
            "W19Walk::Hole",
            "notpres",
        ] {
            assert!(census.contains(needle), "census lost {needle}");
        }
        let doc = read_anchor(IMPL_DOC);
        for needle in ["Hole", "re-wedge", "unproven"] {
            assert!(doc.contains(needle), "impl doc lost {needle}");
        }
        let lib = read_anchor(LIB);
        assert!(
            !lib.contains("w19_deliver_vector"),
            "lib.rs still names w19_deliver_vector"
        );
        assert!(
            lib.contains("w19_deliver_verdict"),
            "lib.rs lost the verdict name"
        );

        // The committed re-run log carries the two-field census:
        // translation verdict, then the gate verdict.
        let log = read_anchor(CORR_LOG);
        let gate_line = log
            .lines()
            .find(|l| l.contains("w19 wedge: idt=") && l.contains("gate8="))
            .expect("a gate census line");
        assert!(
            gate_line.contains("gate8=0x40:ok:notpres")
                || gate_line.contains(":present")
                || gate_line.contains(":unproven")
                || gate_line.contains(":blim")
                || gate_line.contains(":unmap"),
            "gate census line lacks the verdict field: {gate_line}"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w19rt_rev*` pin is present verbatim in the
    /// frozen review file, every finding id is named in the review
    /// doc, and the corrective addendum closes exactly the four
    /// findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w19rt_rev1_escalated_inject_unpaired_code",
            "defect_m_w19rt_rev2_df_door_claim_overbroad",
            "defect_m_w19rt_rev3_real_mode_ivt_unmodeled",
            "defect_n_w19rt_rev4",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the review file"
            );
        }
        for n in 1..=4 {
            assert!(
                doc.contains(&format!("F-W19RT-REV-{n}")),
                "finding F-W19RT-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            4,
            "addendum must close exactly the four findings"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + committed re-run log all present; US-ASCII
    /// on this file, the corr doc, the corrected impl doc, and the
    /// review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w19-reset-trampoline |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w19-reset-trampoline |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w19_reset_trampoline;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w19_reset_trampoline;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w19_reset_trampoline\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| corr-w19-reset-trampoline |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        assert!(anchor_path(CORR_LOG).exists(), "carrier re-run log absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=4 {
            assert!(
                corr.contains(&format!("F-W19RT-REV-{n}")),
                "corr doc missing F-W19RT-REV-{n}"
            );
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(IMPL_DOC).is_ascii(), "impl doc US-ASCII");
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
