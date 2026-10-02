//! Pins for lane `w18-starve-bound` -- the root-cause/verification
//! lane over the write-#PF starvation the w17-clean-reboot lane's
//! canonical log recorded: 512 consecutive door-refused vec=14
//! reflects at `rip=0xffffffff822ac270` (CR2 `0x4dc45d`, err=0x2)
//! behind what that lane's doc called a parked vec=0xec LVTT head.
//!
//! ROOT CAUSE -- ARTIFACT DRIFT, not a live hole. The canonical
//! `kernel/logs/w17-clean-reboot/carrier-release.host-smp1-m768.log`
//! was produced by `e23461e68`, whose tree predates the
//! w17-inject-starvation impl `794f28019`
//! (`git merge-base --is-ancestor` = false). On that tree the
//! door's occupancy pre-pass refused ANY latched slot, so a parked
//! vec=0xec refused every vec=14 reflect forever. The log's own
//! census void proves the binary had no w17 machinery: zero
//! `w16 inject defer` / `w16 def` / `w17 demote` / `w17 relatch` /
//! `w17 phantom` lines across the artifact's 39,719 lines --
//! impossible on merged truth, where a parked 0xec must repark
//! with census or demote at age 33. /* Re-aim
//! (corr-w18-starve-bound): F-W18SB-REV-1 -- the line count was a
//! stale transposition of the sibling w17-inject-starvation log's
//! size; 39,719 is the committed artifact's own. */
//!
//! MERGED-TRUTH PROOF (this lane, zero production bytes):
//!
//! * `inject_demotable` admits the exception-class commit
//!   (vector <32) over a parked ext-int head (>=32), and
//!   `inject_pending_demotable` extends the same rule to the
//!   Vm-level latch -- the vec=14 reflect stages past staged=0xec
//!   every time;
//! * `W17_STAGED_INJECT_MAX_PARK` (32) bounds every re-park cycle,
//!   so even a non-demotable parked head (staged <32, e.g. an NMI
//!   deferred behind interruptibility) frees the slot at age 33 --
//!   the demoted vector re-competes through `staged_inject_tail`;
//! * an occupancy probe at the refuse site (instrumented run,
//!   removed after capture) caught a legit refuse shape:
//!   `w18 occ vec=0x30` behind `staged=Some(0xec) age=6`
//!   -- a >=32 async commit correctly yielding to a parked
//!   ext-int, not an exception starving; /* Re-aim
//!   (corr-w18-starve-bound): F-W18SB-REV-2 -- >=32-over->=32 is
//!   one of several residual refuse classes, not the only one. */
//! * the canonical carrier on the unmodified tree committed every
//!   presented `w16 inj v=0xe` reflect, fired
//!   `w17 demote vec=0xec age=33`, and carried the guest past
//!   copy_bootdata / e820 / earlycon into ring-3 userspace exits.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const VM_RS: &str = "kernel/src/vm.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const NEW_LOG: &str = "kernel/logs/w18-starve-bound/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w18-starve-bound/carrier-release.host-smp1-m768.probe.log";
    const LANE_DOC: &str = "docs/tracku/W18_STARVE_BOUND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w18-starve-bound.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The briefed invariant -- an exception reflect must never
    /// starve behind ANY parked interrupt class -- is discharged by
    /// four cooperating pieces, all present on merged truth: the
    /// door's demotable admit (staged head AND Vm latch), the
    /// consume-side demote arm inside both commit paths, the
    /// re-park age bound, and the tail's <32 promotion.
    #[test]
    fn exception_reflect_never_starves_mechanism() {
        let vm = read_anchor(VM_RS);
        for needle in [
            "pub fn inject_demotable(vcpu: &VcpuObject, vector: u8) -> bool",
            "matches!(vcpu.staged_inject, Some(v) if v >= 32)",
            "pub fn inject_pending_demotable(&self, vector: u8) -> bool",
            "matches!(self.irq_injection.pending_vector, Some(pv) if vector < 32 && pv >= 32)",
            "if vector < 32 && staged >= 32 {",
            "(staged, vcpu.staged_inject_code.take())",
        ] {
            assert!(vm.contains(needle), "vm.rs lost {needle}");
        }
        assert_eq!(
            vm.matches("if vector < 32 && staged >= 32 {").count(),
            2,
            "demote must ride both commit arms"
        );
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "const W17_STAGED_INJECT_MAX_PARK: u32 = 32;",
            "let age = if deferred_vector == staged_slot {",
            "(*vcpu).staged_inject_age.saturating_add(1)",
            "if age <= W17_STAGED_INJECT_MAX_PARK {",
            "(*vcpu).staged_inject = deferred_vector;",
            "\"[HYP] w17 demote vec={:#x} age={}\"",
            "\"[HYP] w17 starve drop vec={:#x}\"",
            "position(|(v, _)| *v < 32)",
        ] {
            assert!(run.contains(needle), "vmxrun lost {needle}");
        }
        let space = read_anchor(SPACE_RS);
        for needle in [
            "vm::VmObject::inject_occupied(&**vcpu_ptr)",
            "&& !vm::VmObject::inject_demotable(&**vcpu_ptr, vector)",
            "irq_injection.pending_vector.is_some()\n                    && !pending_demotable",
            "let pending_demotable =",
            "if !pending_demotable {",
            "return Err(VmmError::InjectOccupied);",
        ] {
            assert!(space.contains(needle), "space.rs lost {needle}");
        }
    }

    /// The refuse boundary for a vector <32 commit: it is
    /// refused iff some occupant is itself <32 (staged head or
    /// pending latch) -- and every <32 occupant is bounded: an
    /// exception head is armed ty=3 unconditionally (delivers, never
    /// parks), an NMI head parks through the age-bound repark and
    /// demotes at 33, and a pending <32 is taken on the next
    /// consume. Everything >=32 is demotable for an exception
    /// commit. The refuse site stays the visible
    /// `InjectOccupied`, not a silent swallow.
    /// /* Re-aim (corr-w18-starve-bound): F-W18SB-REV-2 -- this is
    /// the <32-commit boundary, scoped down from the original
    /// "only remaining refuse class" title; >=32 commits refuse
    /// over more shapes (full enumeration in the lane doc). */
    #[test]
    fn refuse_class_is_bounded_low_vector_only() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            // NMI defers on the interruptibility shadow; the park
            // rides the same age bound.
            "} else if ty == 2 {",
            "(*vcpu).staged_inject_age = age;",
            // Exceptions arm unconditionally -- a <32 staged head
            // can never sit parked (ty=3 rides the unconditional
            // arm: intr_info has no defer branch at all).
            "if intst & 0b1111 != 0 {",
            "((vector as u64) | (ty << 8) | (1u64 << 31), 0)",
            "(((ty == 3 && code.is_some()) as u64) << 11)",
            // The consume still takes both latches each pass.
            "let staged = (*vcpu).staged_inject.take();",
            "let pending = (*vm).irq_injection.pending_vector.take();",
        ] {
            assert!(run.contains(needle), "vmxrun lost {needle}");
        }
        let space = read_anchor(SPACE_RS);
        let occ = space.find("let occupied =").expect("occupied pre-pass");
        let err = space
            .find("return Err(VmmError::InjectOccupied);")
            .expect("refuse");
        assert!(occ < err, "occupancy pre-pass must precede refuse");
    }

    /// The instrumented probe run (kernel carried a bounded
    /// refuse-site dump, reverted before commit): the single
    /// refusal captured mid-run names the parked LVTT head and its
    /// age -- `staged=Some(0xec) age=6` refusing a vec=0x30 async
    /// commit, with `w17 demote vec=0xec age=33` freeing the slot
    /// the same phase. No <32 occupant ever appears -- the
    /// pre-fix storm shape is unreachable.
    #[test]
    fn probe_log_names_the_occupancy_image() {
        let log = read_anchor(PROBE_LOG);
        for needle in [
            "[HYP] w18 occ vec=0x30 pend=None",
            "[HYP] w18 occ vcpu staged=Some(236)",
            "[HYP] w17 demote vec=0xec age=33",
            "[vmm_smoke] w16 inj v=0xe",
            "[HYP] w16 inject defer vec=0xec window=true",
        ] {
            assert!(log.contains(needle), "probe log lost {needle}");
        }
        // The exact storm shape closed: a vec=14 reflect commit
        // demoted the parked 0xec head -- exc=0xe prints the
        // committing vector (args `(staged, vector)`), the tail
        // element carries the demoted head's staged_inject_code
        // (None), and the commit's code rides the new staged
        // head -- the door-side demote the pre-fix kernel lacked.
        // /* Re-aim (corr-w18-starve-bound): F-W18SB-REV-4. */
        assert!(
            log.contains("[HYP] w17 demote vec=0xec exc=0xe"),
            "probe log lost the door-side exception demote"
        );
    }

    /// The canonical carrier log -- the unmodified merged tree --
    /// records the storm class dead verbatim: all 32 presented
    /// vec=14 reflects committed (`pf_exits=32`, `w16 inj` x32,
    /// `w16 ref` x0), the door-side demote delivered the exact
    /// storm shape (`w17 demote vec=0xec exc=0xe` x2), the park
    /// bound freed the slot on schedule (`age=33` x4), one async
    /// refuse total, the guest reached ring-3 userspace
    /// (user_exits=68), and `w17r starve bound` never printed.
    #[test]
    fn canonical_records_the_storm_gone() {
        let log = read_anchor(NEW_LOG);
        for needle in [
            "[HYP] w17 demote vec=0xec exc=0xe",
            "[HYP] w17 demote vec=0xec age=33",
            "[HYP] w17 tail dup vec=0xec",
            "[vmm_smoke] w16 inj v=0xe",
            "[vmm_smoke] w15 sys entry",
            "cpl=3",
            "[vmm_smoke] w4 run done: exits=12291",
            "[vmm_smoke] w16 done: pf_exits=32",
            "[vmm_smoke] w15 done: kernel_hi=1 user_exits=68",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log lost {needle}");
        }
        // The bound that closed the pre-fix run never fires.
        assert_eq!(
            log.matches("w17r starve bound").count(),
            0,
            "starve bound fired on merged truth"
        );
        // Every presented reflect committed -- zero refused.
        assert_eq!(
            log.matches("w16 ref v=0xe").count(),
            0,
            "a vec=14 reflect was refused on merged truth"
        );
        assert_eq!(
            log.matches("[vmm_smoke] w16 inj v=0xe").count(),
            32,
            "canonical reflect count drifted"
        );
        // Occupied refuses stay an async-class singleton, not a
        // storm (the pre-fix log recorded one per reflect, 512).
        let occupied = log.matches("interrupt inject slot occupied").count();
        assert!(occupied <= 2, "occupied census stormed: {occupied}");
        // The storm rip's class is gone: the leg's `defer` census
        // (every refusal counted) reads 1 -- a lone async deferral,
        // not a 512-run.
        assert!(
            log.contains("defer=1 entered="),
            "w16intx defer census drifted"
        );
    }

    /// The w17 invariants the brief demands preserved -- never
    /// twice, pending preserved, relatch on both surfaces, tail
    /// dedupe -- keep their verbatim shapes on this lane's tree
    /// (zero production bytes means they hold by construction;
    /// these anchors keep the claim pinned).
    #[test]
    fn w17_invariant_shapes_hold() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "let mut head = staged.or(pending);",
            "if sv != pv {",
            "(*vm).irq_injection.pending_vector = Some(pv);",
            "\"[HYP] w17 pend queued vec={:#x}\"",
            "\"[HYP] w17 pend keep vec={:#x}\"",
            "\"[HYP] w17 relatch vec={:#x}\"",
            "\"[HYP] w17 tail dup vec={:#x}\"",
            "\"[HYP] w17 tail drop vec={:#x}\"",
            "\"[HYP] w17 phantom vec={:#x}\"",
            "deferred_ext = ty == 0 && intst & 0b0100 == 0;",
            "let deliverable = intst & 0b0111 == 0 && regs.rflags & 0x200 != 0;",
        ] {
            assert!(run.contains(needle), "vmxrun lost {needle}");
        }
        assert_eq!(
            run.matches("deferred_ext = ty == 0 && intst & 0b0100 == 0;")
                .count(),
            2,
            "re-arm rule must sit on both defer channels"
        );
        assert_eq!(
            run.matches("(*vcpu).staged_inject = inject_vector;")
                .count(),
            2,
            "re-latch must cover both entry-fail surfaces"
        );
        let vm = read_anchor(VM_RS);
        assert_eq!(
            vm.matches("self.irq_injection.pending_vector = Some(vector);")
                .count(),
            1,
            "the single pending writer drifted"
        );
    }

    /// Docs carry the root cause (pre-merge artifact), the
    /// merged-truth mechanism, and the census verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "merge-base --is-ancestor",
            "794f28019",
            "e23461e68",
            "inject_demotable",
            "inject_pending_demotable",
            "W17_STAGED_INJECT_MAX_PARK",
            "staged_inject_age",
            "w17 demote",
            "w18 occ",
            "rip=0xffffffff822ac270",
            "0x4dc45d",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w18-starve-bound |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w18_starve_bound\"",
            "\"| w18-starve-bound |\"",
            "pub mod r_w18_starve_bound;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w18-starve-bound", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w18-starve-bound/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w18_starve_bound;"));
        assert!(successor_admits("| w18-starve-bound |"));
    }
}
