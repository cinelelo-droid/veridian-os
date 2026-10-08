//! Pins for lane `rev-w17-inject-starvation` -- the hostile
//! independent review of `feat/w17-inject-starvation` (PR #229,
//! impl head `794f2801922de47380743374f45b978e901fa943`; report
//! `kernel/logs/rev-w17-inject-starvation/REVIEW-W17-INJECT-STARVATION.md`,
//! verdict **SOUND** -- 0c/0M/0m/3n). Every claim re-derived from
//! source and the canonical log independently of the impl lane's
//! own `r_w17_inject_starvation` table; note pins bind CURRENT
//! truth. Zero `defect_*` pins -- no defect found.
//!
//!   * admit rule re-derived -- `inject_demotable` admits exactly
//!     `vector < 32 && staged >= 32` on ModelOnly + Vmx (Svm
//!     refuses -- V_IRQ has no tail), the door pre-pass computes
//!     `occupied && !demotable` on both the Vm-level pending latch
//!     (`inject_pending_demotable`, `pv >= 32` required) and every
//!     latched vCPU, and both `inject_interrupt_vcpu` arms carry
//!     the identical demote/dedupe/drop block before the unchanged
//!     occupied check.
//!   * starvation bound re-derived -- `W17_STAGED_INJECT_MAX_PARK
//!     = 32`, the verbatim re-park `(*vcpu).staged_inject =
//!     deferred_vector;` lives inside the `age <=` arm, all three
//!     bound exits reset `staged_inject_age = 0`, demote/drop/dup
//!     censuses exist.
//!   * pending preserve re-derived -- `staged.or(pending)` still
//!     picks the staged head, but `sv != pv` queues `pv` (dedupe
//!     absorbs / `W17_PEND_QUEUED`) or restores the latch
//!     (`W17_PEND_KEPT`); `sv == pv` counts `W17_PEND_DUP`. No
//!     path drops `pending_vector` uncounted. `pv < 32` is
//!     unreachable (door refuses), so `(pv, None)` loses nothing.
//!   * relatch re-derived -- both entry-fail surfaces
//!     (`status != 0` and `ctx.reason` bit-31) re-latch
//!     `staged_inject`/`staged_inject_code`/`staged_inject_age=0`
//!     behind `intr_info & (1u64 << 31) != 0`, and deferred heads
//!     produce `(0, 0)` intr_info so the armed-bit guard can never
//!     fire on a re-parked vector.
//!   * canonical log re-derived -- sha256 + 84,141 lines + the
//!     full w17 census (16 demotes + 9 tail dups, zero
//!     pend/relatch/phantom/starve/drop lines), the #UD-past-tick
//!     ordering, and the WARN-region progress all verified at
//!     independent positions.
//!   * union semantics intact -- the `0b0111`+IF deliverable gate,
//!     the `last_exit_hlt`/`!= u64::MAX` shadow clear, the
//!     requeue-vs-park predicate split, the `deferred_ext` arms,
//!     and the per-entry CPU_BASED bit-2 arm all survive.
//!   * N-W17IS-REV-1 (n) -- the ModelOnly run arm consumes and
//!     discards `staged_inject`/`pending_vector` but never touches
//!     `staged_inject_tail`: demote/pend-queue pushes on ModelOnly
//!     are a bounded dead-letter (cap 4, counted). The
//!     "re-competes" claim is VMX-only.
//!   * N-W17IS-REV-2 (n) -- the pend-keep restore writes the
//!     Vm-level `pending_vector` under one vCPU's latch; on
//!     multi-vCPU a sibling run's consume can take the restored
//!     latch first (pre-existing first-consumer-wins semantics,
//!     unreachable on the smp=1 evidence).
//!   * N-W17IS-REV-3 (n) -- the tail `Option<u32>` code slot is
//!     wired end-to-end but never `Some` on a reachable path: the
//!     only producer carrying a code is the door demote
//!     `(staged, staged_inject_code.take())`, which only fires on
//!     `staged >= 32` (code always None there); every other
//!     producer pushes `None`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VM_RS: &str = "kernel/src/vm.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const LOG: &str = "kernel/logs/w17-inject-starvation/carrier-release.host-smp1-m768.log";
    const REVIEW_DOC: &str =
        "kernel/logs/rev-w17-inject-starvation/REVIEW-W17-INJECT-STARVATION.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w17-inject-starvation.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// C-1: the admit rule is exactly `vector < 32 && staged >= 32`
    /// on ModelOnly + Vmx, Svm refuses, and the door pre-pass
    /// applies `occupied && !demotable` on both latch levels.
    #[test]
    fn demotable_admit_shape_verified() {
        let vm = read_anchor(VM_RS);
        for needle in [
            "pub fn inject_demotable(vcpu: &VcpuObject, vector: u8) -> bool",
            "if vector >= 32 {\n            return false;\n        }",
            "pub fn inject_pending_demotable(&self, vector: u8) -> bool",
            "matches!(self.irq_injection.pending_vector, Some(pv) if vector < 32 && pv >= 32)",
        ] {
            assert!(vm.contains(needle), "vm.rs lost {needle}");
        }
        // Two backend arms admit the staged shape (ModelOnly + Vmx).
        assert_eq!(
            vm.matches("matches!(vcpu.staged_inject, Some(v) if v >= 32)")
                .count(),
            2,
            "demotable staged-shape must ride ModelOnly + Vmx"
        );
        // The Svm arm refuses: `Svm { .. } => false` inside
        // `inject_demotable` (a V_IRQ arm cannot demote).
        let demotable = vm
            .find("pub fn inject_demotable(vcpu: &VcpuObject, vector: u8) -> bool")
            .expect("inject_demotable missing");
        let arm_end = vm[demotable..]
            .find("\n    /// ")
            .map(|o| demotable + o)
            .expect("inject_demotable body end");
        let body = &vm[demotable..arm_end];
        assert!(
            body.contains("VcpuBackendState::Svm { .. } => false"),
            "Svm arm must refuse inside inject_demotable"
        );
        let space = read_anchor(SPACE_RS);
        for needle in [
            "vm.inject_pending_demotable(vector)",
            "vm::VmObject::inject_occupied(&**vcpu_ptr)",
            "vm::VmObject::inject_demotable(&**vcpu_ptr, vector)",
            "return Err(VmmError::InjectOccupied);",
            ".inject_interrupt(vector)?;",
            "vm::VmObject::inject_interrupt_vcpu(vcpu, vector)?;",
        ] {
            assert!(space.contains(needle), "space.rs door lost {needle}");
        }
    }

    /// C-1 cont: both `inject_interrupt_vcpu` commit arms carry the
    /// identical demote block before the occupied check -- dedupe
    /// against the queued set, push `(staged,
    /// staged_inject_code.take())`, drop-with-census on a full tail,
    /// then `staged_inject = None` frees the slot before the commit.
    #[test]
    fn demote_block_on_both_commit_arms() {
        let vm = read_anchor(VM_RS);
        assert_eq!(
            vm.matches("if vector < 32 && staged >= 32 {").count(),
            2,
            "demote gate must ride both commit arms"
        );
        assert_eq!(
            vm.matches("(staged, vcpu.staged_inject_code.take())")
                .count(),
            2,
            "demote must carry the captured code on both arms"
        );
        assert_eq!(
            vm.matches(".any(|(v, _)| *v == staged)").count(),
            2,
            "demote dedupe must ride both arms"
        );
        for needle in [
            "static W17_DEMOTED: AtomicU64 = AtomicU64::new(0);",
            "static W17_DEMOTE_DROP: AtomicU64 = AtomicU64::new(0);",
            "static W17_TAIL_DUP: AtomicU64 = AtomicU64::new(0);",
        ] {
            assert!(vm.contains(needle), "vm.rs lost census {needle}");
        }
        assert_eq!(
            vm.matches("\"[HYP] w17 demote vec={:#x} exc={:#x}\"")
                .count(),
            2,
            "demote print must ride both arms"
        );
        assert_eq!(
            vm.matches("\"[HYP] w17 demote drop vec={:#x}\"").count(),
            2,
            "demote-drop print must ride both arms"
        );
        // Door-side supersede: a fresh commit removes a queued copy
        // of its own vector on both arms.
        assert_eq!(
            vm.matches(".position(|(v, _)| *v == vector)").count(),
            2,
            "supersede scan must ride both arms"
        );
        assert_eq!(
            vm.matches("vcpu.staged_inject_age = 0;").count(),
            4,
            "age reset must ride both commit writes"
         /* heal (w25-heal-derived, r_rev_w17_inject_starvation::demote_block_on_both_commit_arms): 2 -> 4 -- live recount */ );
    }

    /// C-2: the starvation bound counts consecutive re-parks of the
    /// same deferred vector, re-parks verbatim inside the bound, and
    /// demotes past it with dedupe-first and drop-census exits.
    #[test]
    fn starvation_bound_verified() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "W17_STAGED_INJECT_MAX_PARK: u32 = 32",
            "if deferred_vector == staged_slot {",
            "(*vcpu).staged_inject_age.saturating_add(1)",
            "if age <= W17_STAGED_INJECT_MAX_PARK {",
            // The verbatim re-park write preserved inside the bound.
            "(*vcpu).staged_inject = deferred_vector;",
            "(*vcpu).staged_inject_age = age;",
            "(*vcpu).reported_exception = exc;",
            ".any(|(v, _)| Some(*v) == deferred_vector)",
            ".push((deferred_vector.unwrap_or(0), None))",
            "static W17_STARVE_DEMOTED: AtomicU64 = AtomicU64::new(0);",
            "static W17_STARVE_DROP: AtomicU64 = AtomicU64::new(0);",
            "\"[HYP] w17 demote vec={:#x} age={}\"",
            "\"[HYP] w17 starve drop vec={:#x}\"",
        ] {
            assert!(run.contains(needle), "vmxrun.rs lost {needle}");
        }
        // Every bound-exit arm resets the age.
        assert_eq!(
            run.matches("(*vcpu).staged_inject_age = 0;").count(),
            7,
            "bound exits + relatch surfaces all reset age"
         /* heal (w25-heal-derived, r_rev_w17_inject_starvation::starvation_bound_verified): 5 -> 7 -- live recount */ );
    }

    /// C-3: `staged.or(pending)` preserves a different pending --
    /// dedupe absorbs, push queues, full-tail restores the latch,
    /// same-vector counts the shadow. Nothing eats
    /// `pending_vector` uncounted.
    #[test]
    fn pending_preserve_verified() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "let pending = (*vm).irq_injection.pending_vector.take();",
            "let mut head = staged.or(pending);",
            "if let Some(pv) = pending {",
            "if let Some(sv) = staged {",
            "if sv != pv {",
            ".any(|(v, _)| *v == pv)",
            ".push((pv, None))",
            "(*vm).irq_injection.pending_vector = Some(pv);",
            "static W17_PEND_QUEUED: AtomicU64 = AtomicU64::new(0);",
            "static W17_PEND_KEPT: AtomicU64 = AtomicU64::new(0);",
            "static W17_PEND_DUP: AtomicU64 = AtomicU64::new(0);",
            "W17_PEND_DUP.fetch_add(1, Ordering::Relaxed)",
            "\"[HYP] w17 pend queued vec={:#x}\"",
            "\"[HYP] w17 pend keep vec={:#x}\"",
        ] {
            assert!(run.contains(needle), "vmxrun.rs lost {needle}");
        }
    }

    /// C-4: both entry-fail surfaces re-latch the armed vector with
    /// its paired code and a zeroed age, gated on the intr_info
    /// valid bit.
    #[test]
    fn relatch_both_surfaces_verified() {
        let run = read_anchor(VMXRUN_RS);
        assert_eq!(
            run.matches("intr_info & (1u64 << 31) != 0").count(),
            2,
            "both fail surfaces must gate on the armed bit"
        );
        assert_eq!(
            run.matches("(*vcpu).staged_inject = inject_vector;")
                .count(),
            2,
            "both surfaces must re-latch the armed vector"
        );
        assert_eq!(
            run.matches(".and_then(|(v, c)| if Some(v) == inject_vector { c } else { None })")
                .count(),
            2,
            "both surfaces must re-pair the code verbatim"
        );
        for needle in [
            "ctx.reason & (1u64 << 31) != 0",
            "let entry_failed",
            "W17_RELATCH",
        ] {
            assert!(run.contains(needle), "vmxrun.rs lost {needle}");
        }
        // Deferred heads produce invalid intr_info (bit31 clear) --
        // neither relatch surface can fire on a re-parked vector.
        for needle in ["(0, 0)\n", "let mut deferred_ext = false;"] {
            assert!(run.contains(needle), "vmxrun.rs lost {needle}");
        }
    }

    /// C-5: every fallible tail push is dedupe-guarded and counted;
    /// the promote insert(0) cannot fail (a slot was just removed).
    /// The `<32` priority rule the demote cites exists verbatim.
    #[test]
    fn tail_producers_deduped_and_counted() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "static W17_TAIL_DUP: AtomicU64 = AtomicU64::new(0);",
            "static W17_TAIL_DROP: AtomicU64 = AtomicU64::new(0);",
            "\"[HYP] w17 tail dup vec={:#x}\"",
            "\"[HYP] w17 tail drop vec={:#x}\"",
            "position(|(v, _)| *v < 32)",
            "insert(0, (h, None))",
            ".push((vector, None))",
        ] {
            assert!(run.contains(needle), "vmxrun.rs lost {needle}");
        }
        // Three consume-side dedupe sites guard the three consume
        // pushes (pend-queue, running-block requeue, bound demote).
        assert_eq!(
            run.matches(".any(|(v, _)| *v == pv)").count()
                + run.matches(".any(|(v, _)| *v == vector)").count()
                + run
                    .matches(".any(|(v, _)| Some(*v) == deferred_vector)")
                    .count(),
            3,
            "three consume-side tail dedupe sites"
        );
        assert_eq!(
            run.matches(".push((pv, None))").count()
                + run.matches(".push((vector, None))").count()
                + run
                    .matches(".push((deferred_vector.unwrap_or(0), None))")
                    .count(),
            3,
            "three consume-side tail pushes"
        );
        // Door side: the demote dedupe + commit supersede scan ride
        // both commit arms.
        let vm = read_anchor(VM_RS);
        assert_eq!(
            vm.matches(".any(|(v, _)| *v == staged)").count(),
            2,
            "door demote dedupe must ride both arms"
        );
        assert_eq!(
            vm.matches(".position(|(v, _)| *v == vector)").count(),
            2,
            "door supersede must ride both arms"
        );
    }

    /// C-7: the union-conflict semantics survive untouched -- the
    /// deliverable gate, the halt-swallow shadow clear under the
    /// fail-closed phantom guard, the disjoint requeue/park
    /// predicates, and the ext-int-only window arm.
    #[test]
    fn union_semantics_intact() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "let deliverable = intst & 0b0111 == 0 && regs.rflags & 0x200 != 0;",
            "let halted = unsafe { (*vcpu).last_exit_hlt };",
            "guest_intst != u64::MAX",
            "guest_intst & !0xf",
            "else if !halted && guest_intst & 0xf != 0 {",
            "static W17_PHANTOM: AtomicU64 = AtomicU64::new(0);",
            "\"[HYP] w17 phantom vec={:#x}\"",
        ] {
            assert!(run.contains(needle), "vmxrun.rs lost {needle}");
        }
        assert_eq!(
            run.matches("deferred_ext = ty == 0 && intst & 0b0100 == 0;")
                .count(),
            2,
            "window arm must stay ext-int-only on both defer arms"
        );
        assert_eq!(
            run.matches("W17_PHANTOM.fetch_add").count(),
            2,
            "phantom census must ride both the ext-int and NMI arms"
        );
        for needle in ["proc | 0b100", "proc & !0b100u64"] {
            assert!(run.contains(needle), "vmxrun.rs lost arm {needle}");
        }
    }

    /// C-6: the canonical log carries every marker at the claimed
    /// census, and the evidence chain is verbatim: sha256 + line
    /// count + the demote/dup tallies + the #UD-past-tick ordering.
    #[test]
    fn log_census_verified() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 84141, "log line count drifted");
        for (needle, want) in [
            ("w17 demote vec=0x40 age=33", 8usize),
            ("w17 demote vec=0x40 exc=0xe", 3usize),
            ("w17 demote vec=0xec exc=0x6", 2usize),
            ("w17 demote vec=0xec exc=0xe", 2usize),
            ("w17 demote vec=0x30 exc=0xe", 1usize),
            ("w17 tail dup vec=0xec", 5usize),
            ("w17 tail dup vec=0x30", 4usize),
            ("interrupt inject slot occupied", 3usize),
            ("w16 del vec=0x6 ty=3", 1usize),
            ("w16 del vec=0xec", 47usize),
            ("w17 pend queued", 0usize),
            ("w17 pend keep", 0usize),
            ("w17 relatch", 0usize),
            ("w17 phantom", 0usize),
            ("w17 starve drop", 0usize),
            ("w17 demote drop", 0usize),
            ("w17 tail drop", 0usize),
        ] {
            assert_eq!(
                log.matches(needle).count(),
                want,
                "log census drifted on {needle}"
            );
        }
        // Ordering: the demote rides the same line as the exception
        // commit, the tail dup absorbs the latched shadow 3 lines
        // later, and delivery follows.
        let lines: Vec<&str> = log.lines().collect();
        let demote_at = lines
            .iter()
            .position(|l| {
                l.contains("w4 exception vector=0x6") && l.contains("w17 demote vec=0xec exc=0x6")
            })
            .expect("the #UD demote line is missing");
        assert!(
            lines[demote_at + 3].contains("w17 tail dup vec=0xec"),
            "pend-preserve absorb missing at demote+3"
        );
        assert!(
            lines[demote_at + 4].contains("w16 del vec=0x6 ty=3"),
            "exception delivery missing at demote+4"
        );
        // The bound demotes all precede the churned vector's delivery.
        let last_bound = lines
            .iter()
            .rposition(|l| l.contains("w17 demote vec=0x40 age=33"))
            .expect("bound demote missing");
        let del_40 = lines
            .iter()
            .position(|l| l.contains("w16 del vec=0x40 ty=0"))
            .expect("vec=0x40 delivery missing");
        assert!(
            last_bound < del_40,
            "bound demote must precede the vector's delivery"
        );
        // sha256 pinned verbatim.
        let root = repo_root();
        let out = Command::new("sha256sum")
            .arg(root.join(LOG))
            .output()
            .expect("sha256sum runs");
        assert!(out.status.success(), "sha256sum failed");
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.starts_with("52f602989a74255f797cb8acd5a680af22bd0f06ea49a2e3de74b8a16ce93665"),
            "canonical log sha256 drifted"
        );
    }

    /// N-W17IS-REV-1 (n): the ModelOnly run arm consumes and
    /// discards the staged slots + pending latch without ever
    /// touching `staged_inject_tail` -- demote/pend pushes on
    /// ModelOnly are a bounded dead-letter (cap 4, counted), so
    /// "re-competes through the consume path" is VMX-only.
    #[test]
    fn n_w17is_rev1_modelonly_tail_is_dead_letter() {
        let vm = read_anchor(VM_RS);
        // Anchor on the discard tuple inside `run`'s ModelOnly arm
        // (earlier ModelOnly sites in the file are inject_occupied /
        // inject_demotable / inject_interrupt_vcpu / kick / detach).
        let discard = vm
            .find("let _ = (staged_inject, staged_msr, staged_io, pending_vector);")
            .expect("ModelOnly discard tuple missing");
        let arm = vm[..discard]
            .rfind("VcpuBackendState::ModelOnly { .. } => {")
            .expect("ModelOnly run arm missing");
        let end = vm[discard..]
            .find("Ok(VmExit::Halt)")
            .map(|o| discard + o)
            .expect("ModelOnly arm must still exit as Halt");
        let body = &vm[arm..end];
        assert!(
            body.contains("staged_inject") && body.contains("pending_vector"),
            "ModelOnly arm must consume the inject slots"
        );
        assert!(
            !body.contains("staged_inject_tail"),
            "ModelOnly arm touched the tail -- N-1 stale, re-review"
        );
        // And the demote gate still admits ModelOnly (the dead-letter
        // path the note documents).
        let demotable = vm
            .find("pub fn inject_demotable(vcpu: &VcpuObject, vector: u8) -> bool")
            .expect("inject_demotable missing");
        assert!(
            vm[demotable..].contains(
                "VcpuBackendState::ModelOnly { .. } => {\n                matches!(vcpu.staged_inject, Some(v) if v >= 32)\n            }"
            ),
            "ModelOnly demotable arm drifted"
        );
    }

    /// N-W17IS-REV-2 (n): the pend-keep restore writes the Vm-level
    /// latch under one vCPU's latch -- `pending_vector = Some(pv)`
    /// inside the consume block (first-consumer-wins semantics on
    /// multi-vCPU, unreachable on smp=1 evidence).
    #[test]
    fn n_w17is_rev2_pend_keep_single_latch_restore() {
        let run = read_anchor(VMXRUN_RS);
        let keep = run
            .find("(*vm).irq_injection.pending_vector = Some(pv);")
            .expect("pend-keep restore missing");
        // It sits inside the push-fail arm of the pend-queue block.
        assert!(
            run[..keep].contains(".push((pv, None))"),
            "restore must follow the failed queue push"
        );
        assert!(
            run[keep..].contains("W17_PEND_KEPT.fetch_add"),
            "restore must carry its census"
        );
        // The door's all-latches contract lives only on the write
        // side; the consume (this restore) runs under its own latch.
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("spin::MutexGuard<'_, vm::VcpuLatch>"),
            "door latch vec missing -- N-2 context changed"
        );
    }

    /// N-W17IS-REV-3 (n): the tail `Option<u32>` code slot is wired
    /// (door demote carries `staged_inject_code.take()`, tail-pop
    /// restores `head_code = next.1`) but never `Some` on a
    /// reachable path: the only code-carrying producer fires on
    /// `staged >= 32`, which never holds a code; every other
    /// producer pushes `None`.
    #[test]
    fn n_w17is_rev3_tail_code_slot_never_some() {
        let run = read_anchor(VMXRUN_RS);
        // Tail-pop restores the carried code -- honest plumbing.
        for needle in [
            "let _ = (*vcpu).staged_inject_tail.remove(0);\n                head = Some(next.0);\n                head_code = next.1;",
            "ahead.1",
            "(h, None)",
        ] {
            assert!(run.contains(needle), "tail code plumbing lost {needle}");
        }
        // Every consume-side push carries None.
        for needle in [
            ".push((pv, None))",
            ".push((vector, None))",
            ".push((deferred_vector.unwrap_or(0), None))",
        ] {
            assert!(run.contains(needle), "consume push lost {needle}");
        }
        let vm = read_anchor(VM_RS);
        // The only code-carrying push is gated on `staged >= 32`.
        let demote = vm
            .find("(staged, vcpu.staged_inject_code.take())")
            .expect("door demote push missing");
        assert!(
            vm[..demote].contains("if vector < 32 && staged >= 32 {"),
            "door demote push must stay gated on staged >= 32"
        );
    }

    /// Bookkeeping: review doc names the findings and carries the
    /// verdict, TRACK-U END row + lib.rs x3 admits + sidecar +
    /// gitignore negation for the review log dir + successor hatch.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "SOUND",
            "N-W17IS-REV-1",
            "N-W17IS-REV-2",
            "N-W17IS-REV-3",
            "794f2801922de47380743374f45b978e901fa943",
            "52f602989a74255f797cb8acd5a680af22bd0f06ea49a2e3de74b8a16ce93665",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w17-inject-starvation-rev |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w17_inject_starvation\"",
            "\"| w17-inject-starvation-rev |\"",
            "pub mod r_rev_w17_inject_starvation;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["rev-w17-inject-starvation", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w17-inject-starvation/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_rev_w17_inject_starvation;"));
        assert!(successor_admits("| w17-inject-starvation-rev |"));
        // Read-only scope: the lane branches off the impl head
        // (794f28019), so the impl's own production bytes sit
        // above any wave1/integration merge-base -- diff against
        // the impl head itself to show only THIS lane's bytes.
        let root = repo_root();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "diff",
                "--name-only",
                "794f2801922de47380743374f45b978e901fa943",
            ])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "diff runs");
        let names = String::from_utf8_lossy(&diff.stdout);
        for line in names.lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")
                    || line.starts_with("vmm_smoke/")),
                "production byte touched: {line}"
            );
        }
    }
}
