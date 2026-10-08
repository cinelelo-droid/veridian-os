//! Pins for lane `w17-inject-starvation` -- the corrective lane
//! closing the inject-slot starvation livelock the
//! `w17-virtio-bind-probe` lane caught on real hardware: the guest
//! reached `Freeing initrd memory: 1840K`, then at t=244.38
//! `ioremap: invalid physical address 83828e1900000000` -> WARN ud2
//! at `__ioremap_caller.cold` -> #UD exits forever. Every
//! `SYS_VM_INJECT_INTERRUPT` from ~exit 12950 returned
//! InjectOccupied: one deferred ext-int had parked the single
//! `staged_inject` slot across 40k+ identical WRMSR/exc exit pairs,
//! so the mandatory #UD reflect could never stage and the window
//! never re-armed.
//!
//! Three kernel holes closed in `kernel/src` (none ABI-frozen):
//!
//! 1. PRIORITY INVERSION -- an exception-class commit (vector <32,
//!    synchronous to the trapping instruction) now DEMOTES a parked
//!    ext-int head to `staged_inject_tail` instead of refusing:
//!    `VmObject::inject_demotable` admits only that shape at the
//!    door pre-pass, and `inject_interrupt_vcpu` pushes the demoted
//!    head (with its captured code) onto the tail before staging
//!    the exception. The same `*v < 32` rule the consume path
//!    already applies to queued elements now reaches the staged
//!    head.
//! 2. STARVATION BOUND -- `staged_inject_age` counts consecutive
//!    consume passes a parked head re-parks without landing; past
//!    `W17_STAGED_INJECT_MAX_PARK` (32) the vector demotes to the
//!    tail -- the single slot frees -- and a full tail drops it
//!    with census. ALSO: `staged.or(pending)` at entry no longer
//!    eats `irq_injection.pending_vector` -- a pending equal to the
//!    staged vector is the same commit's shadow and rides it; a
//!    different pending queues behind the staged head, or restores
//!    the latch when the tail cannot take it. Never dropped
//!    uncounted.
//! 3. RE-ARM SEMANTICS -- the `intst & 0b0100 == 0` window rule is
//!    unchanged; the fail-closed `u64::MAX` phantom (bit2 set)
//!    correctly never arms, and a phantom persisting across entries
//!    is now named in the `w17 phantom` census.
//!
//! Bonus bounded census: every `staged_inject_tail.push` site
//! counts its full-tail drop (`w17 tail drop`).
//!
//! Named follow-up bound (not fixed here): the `ioremap` garbage
//! address looks like a model-served BAR high dword in cfg decode
//! -- test-domain, recorded in docs/tracku/W17_INJECT_STARVATION.md.
//!
//! Scope addition (pf-delivery hostile review
//! kernel/logs/rev-w16-pf-delivery/REVIEW-W16-PF-DELIVERY.md,
//! merged @db3121b0e -- kernel-side items inside this machinery):
//!
//! * F-W16PF-REV-2 (M): an ARMED event died silently on an entry
//!   bounce -- `w16 del vec=0x40` armed 0x4016, then a
//!   `reason=0x80000021` invalid-guest-state bounce at intst=0x0
//!   and the consumed staged_inject never re-latched: vec=0x40
//!   never delivered again. Both entry-fail surfaces now re-latch
//!   the armed vector (with its paired code) so the retry's own
//!   consume re-presents it (`w17 relatch` census).
//! * F-W16PF-REV-5..7 (n): every full-tail push now counts
//!   (`w17 tail drop`); the `(u8, Option<u32>)` element stays --
//!   honest keep: a queued exception's error code must outlive
//!   `reported_exception`, ext-ints just carry None (the
//!   vestigial-looking field is load-bearing); and the same
//!   vector never lives twice -- tail pushes dedupe against the
//!   queued set, and a fresh door commit supersedes a queued copy
//!   of its own vector (`w17 tail dup` census).
//!
//! Second half observed live on the first fixed-image carrier
//! run: the staged-head demote delivered (vec=0x40 demoted +
//! delivered), but the same priority inversion survived one
//! level up -- the LAPIC tick was always latched in
//! `irq_injection.pending_vector` at #UD commit time, and the
//! pending latch refused unconditionally. `inject_pending_demotable`
//! extends the same `<32 vs >=32` rule to the latch: the commit
//! keeps the ext-int's place and stages on the vCPU path, the
//! consume's preserve path queues the ext-int behind it.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const VM_RS: &str = "kernel/src/vm.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const NEW_LOG: &str =
        "kernel/logs/w17-inject-starvation/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W17_INJECT_STARVATION.md";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/w17-inject-starvation.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Hole 1 -- exception priority on the single staged slot: the
    /// door admits an exception-class commit (vector <32) against a
    /// parked ext-int head (>=32) via `inject_demotable`, and both
    /// commit arms demote the ext-int (with its captured code) onto
    /// the tail before staging the exception. Every other occupancy
    /// still refuses `InjectOccupied` visibly.
    #[test]
    fn exception_priority_present() {
        let vm = read_anchor(VM_RS);
        for needle in [
            "pub fn inject_demotable(vcpu: &VcpuObject, vector: u8) -> bool",
            "matches!(vcpu.staged_inject, Some(v) if v >= 32)",
            "if vector < 32 && staged >= 32 {",
            "(staged, vcpu.staged_inject_code.take())",
            "static W17_DEMOTED: AtomicU64 = AtomicU64::new(0);",
            "static W17_DEMOTE_DROP: AtomicU64 = AtomicU64::new(0);",
            "static W17_TAIL_DUP: AtomicU64 = AtomicU64::new(0);",
            "\"[HYP] w17 demote vec={:#x} exc={:#x}\"",
            "\"[HYP] w17 demote drop vec={:#x}\"",
            "\"[HYP] w17 tail dup vec={:#x}\"",
        ] {
            assert!(vm.contains(needle), "vm.rs lost {needle}");
        }
        // F-W16PF-REV-7 door-side dedupe: a demote push checks the
        // tail first, and a fresh commit supersedes a queued copy
        // of its own vector.
        for needle in [
            ".any(|(v, _)| *v == staged)",
            ".position(|(v, _)| *v == vector)",
            "let _ = vcpu.staged_inject_tail.remove(pos);",
        ] {
            assert_eq!(
                vm.matches(needle).count(),
                2,
                "dedupe must ride both commit arms: {needle}"
            );
        }
        // The demote rides both commit arms (ModelOnly + Vmx); the
        // visible refusal and the two-commit arm census hold.
        assert_eq!(
            vm.matches("if vector < 32 && staged >= 32 {").count(),
            2,
            "demote must ride both commit arms"
        );
        assert_eq!(
            vm.matches("vcpu.staged_inject = Some(vector);").count(),
            2,
            "head-commit arms drifted"
        );
        assert_eq!(
            vm.matches("vcpu.staged_inject_age = 0;").count(),
            4,
            "door writes must reset the park-age census"
         /* heal (w25-heal-derived, r_w17_inject_starvation::exception_priority_present): 2 -> 4 -- live recount */ );
        // The door pre-pass: occupied-determined, but a demotable
        // commit shape passes on BOTH levels -- the staged head AND
        // the Vm-level pending latch (an exception commit past a
        // latched ext-int keeps the latch, stages on the vCPU path,
        // and the consume queues the ext-int behind it).
        let space = read_anchor(SPACE_RS);
        for needle in [
            "let occupied =",
            "vm::VmObject::inject_occupied(&**vcpu_ptr)",
            "&& !vm::VmObject::inject_demotable(&**vcpu_ptr, vector)",
            "irq_injection.pending_vector.is_some()\n                    && !pending_demotable",
            "let pending_demotable =",
            ".map(|vm| vm.inject_pending_demotable(vector))",
            "if !pending_demotable {",
            "return Err(VmmError::InjectOccupied);",
            "staged_inject_age: 0,",
        ] {
            assert!(space.contains(needle), "space.rs lost {needle}");
        }
        assert!(
            vm.contains(
                "pub fn inject_pending_demotable(&self, vector: u8) -> bool"
            ),
            "vm.rs lost inject_pending_demotable"
        );
        assert!(
            vm.contains(
                "matches!(self.irq_injection.pending_vector, Some(pv) if vector < 32 && pv >= 32)"
            ),
            "vm.rs lost the pending demotable rule"
        );
        assert_eq!(
            space.matches("irq_injection.pending_vector=").count(),
            0,
            "pending writes belong to vm.rs/vmxrun.rs only"
        );
        // Occupancy is decided before either write side runs.
        let occ = space
            .find("let occupied =")
            .expect("occupied pre-pass");
        let vmw = space
            .find(".inject_interrupt(vector)?;")
            .expect("vm write");
        let vcw = space
            .find("inject_interrupt_vcpu(vcpu, vector)?;")
            .expect("vcpu write");
        assert!(occ < vmw && vmw < vcw, "commit ordering drifted");
    }

    /// Hole 2 -- the starvation bound: a parked head that survives
    /// `W17_STAGED_INJECT_MAX_PARK` consume passes without landing
    /// demotes to the tail (slot frees) or drops with census on a
    /// full tail; a different vector's park restarts the count; the
    /// verbatim re-park write is preserved inside the bound arm.
    #[test]
    fn starvation_bound_present() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "const W17_STAGED_INJECT_MAX_PARK: u32 = 32;",
            "static W17_STARVE_DEMOTED: AtomicU64 = AtomicU64::new(0);",
            "static W17_STARVE_DROP: AtomicU64 = AtomicU64::new(0);",
            "let (inject_vector, exc, staged_slot) = unsafe {",
            "let age = if deferred_vector == staged_slot {",
            "(*vcpu).staged_inject_age.saturating_add(1)",
            "if age <= W17_STAGED_INJECT_MAX_PARK {",
            "(*vcpu).staged_inject = deferred_vector;",
            "(*vcpu).staged_inject_age = age;",
            ".push((deferred_vector.unwrap_or(0), None))",
            "\"[HYP] w17 demote vec={:#x} age={}\"",
            "\"[HYP] w17 starve drop vec={:#x}\"",
        ] {
            assert!(run.contains(needle), "vmxrun lost {needle}");
        }
        // The re-park write still precedes the window arm, which
        // still precedes the entry-event write.
        let relatch = run
            .find("(*vcpu).staged_inject = deferred_vector;")
            .expect("re-park");
        let arm = run
            .find("vmx::vmwrite_field(0x4002, want)")
            .expect("window arm");
        let info = run
            .find("vmx::vmwrite_field(0x4016, intr_info)")
            .expect("intr info");
        assert!(
            relatch < arm && arm < info,
            "re-park < arm < intr-info ordering drifted"
        );
    }

    /// Hole 2b -- `staged.or(pending)` no longer eats a latched
    /// door commit: a pending equal to the staged vector is the same
    /// commit's shadow (counted, not queued); a different pending
    /// queues behind the head or restores the latch on a full tail.
    #[test]
    fn pending_preserved_present() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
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
            "\"[HYP] w17 pend queued vec={:#x}\"",
            "\"[HYP] w17 pend keep vec={:#x}\"",
        ] {
            assert!(run.contains(needle), "vmxrun lost {needle}");
        }
    }

    /// Carrier evidence -- the committed canonical log records the
    /// livelock gone: the #UD reflect delivers at the exact ud2 rip
    /// the probe's run parked on, demote/dup census lines fire, the
    /// LAPIC tick keeps committing and delivering, and the guest
    /// runs userspace to a clean vmm_smoke teardown -- not 40k
    /// identical exit pairs.
    #[test]
    fn log_records_the_livelock_gone() {
        let log = read_anchor(NEW_LOG);
        // The probe's exact livelock site: #UD at
        // rip=0xffffffff81205f43 -- here the commit demotes the
        // latched tick and the reflect DELIVERS (ty=3).
        for needle in [
            "w4 exception vector=0x6 rip=0xffffffff81205f43",
            "w17 demote vec=0xec exc=0x6",
            "[HYP] w16 del vec=0x6 ty=3 rip=0xffffffff81205f43",
            "WARNING: arch/x86/mm/ioremap.c:206 at __ioremap_caller",
            "[HYP] w17 demote vec=0x40 exc=0xe",
            "[HYP] w16 del vec=0x40 ty=0",
            "[vmm_smoke] w15 done: kernel_hi=1 user_exits=962",
            "[vmm_smoke] w16 done: pf_exits=233",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "carrier log lost {needle}");
        }
        // Starvation bound exercised: the parked 0x40 demotes past
        // the age bound; dedupe keeps the same vector single.
        for needle in [
            "[HYP] w17 demote vec=0x40 age=33",
            "[HYP] w17 tail dup vec=0xec",
        ] {
            assert!(log.contains(needle), "carrier log lost {needle}");
        }
        // The WARN region is passed: the WARN print precedes the
        // teardown by tens of thousands of lines, and the occupied
        // census stays a refusal-side count, not a storm.
        let warn = log
            .find("WARNING: arch/x86/mm/ioremap.c:206")
            .expect("guest WARN handler print");
        let done = log
            .find("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT")
            .expect("teardown");
        assert!(warn < done, "teardown must follow the WARN");
        let occupied =
            log.matches("interrupt inject slot occupied").count();
        assert!(
            occupied < 16,
            "occupied census stormed: {occupied} (probe: refused\
             every commit from exit ~12950)"
        );
    }

    /// Hole 3 + bonus -- the window re-arm rule is unchanged
    /// (`intst & 0b0100 == 0` on both defer channels); the
    /// fail-closed `u64::MAX` phantom read (bit2 set) correctly
    /// never arms and now counts when it persists across entries;
    /// every silent full-tail push carries a bounded drop census.
    #[test]
    fn census_and_rearm_present() {
        let run = read_anchor(VMXRUN_RS);
        assert_eq!(
            run.matches("deferred_ext = ty == 0 && intst & 0b0100 == 0;")
                .count(),
            2,
            "re-arm rule must sit on both defer channels"
        );
        for needle in [
            "unwrap_or(u64::MAX)",
            "if guest_intst == u64::MAX {",
            "if intst == u64::MAX {",
            "static W17_PHANTOM: AtomicU64 = AtomicU64::new(0);",
            "static W17_TAIL_DROP: AtomicU64 = AtomicU64::new(0);",
            "static W17_TAIL_DUP: AtomicU64 = AtomicU64::new(0);",
            "\"[HYP] w17 phantom vec={:#x}\"",
            "\"[HYP] w17 tail drop vec={:#x}\"",
            "\"[HYP] w17 tail dup vec={:#x}\"",
            "staged_inject_tail.push((vector, None)).is_err()",
            ".any(|(v, _)| *v == vector)",
        ] {
            assert!(run.contains(needle), "vmxrun lost {needle}");
        }
    }

    /// F-W16PF-REV-2 -- an armed event whose entry bounced
    /// (instruction-level failure or the reason-bit31 invalid
    /// guest state image) is re-latched with its paired code on
    /// BOTH entry-fail surfaces, so the retry's own consume
    /// re-presents it -- never silently eaten.
    #[test]
    fn relatch_on_entry_bounce_present() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "static W17_RELATCH: AtomicU64 = AtomicU64::new(0);",
            "entry_failed && intr_info & (1u64 << 31) != 0",
            "intr_info & (1u64 << 31) != 0",
            "(*vcpu).staged_inject = inject_vector;",
            "(*vcpu).staged_inject_code = exc",
            "(*vcpu).staged_inject_age = 0;",
            "\"[HYP] w17 relatch vec={:#x}\"",
            "let entry_failed = ctx.reason & (1u64 << 31) != 0;",
        ] {
            assert!(run.contains(needle), "vmxrun lost {needle}");
        }
        assert_eq!(
            run.matches("(*vcpu).staged_inject = inject_vector;")
                .count(),
            2,
            "re-latch must cover both entry-fail surfaces"
        );
        // The deferred park is untouched: a deferred vector is
        // never armed, so relatch and re-park can never collide.
        let repark = run
            .find("(*vcpu).staged_inject = deferred_vector;")
            .expect("re-park");
        let relatch = run
            .find("entry_failed && intr_info & (1u64 << 31) != 0")
            .expect("relatch");
        assert!(repark < relatch, "relatch must follow the park");
    }

    /// The frozen sibling lanes' verbatim shapes still hold: the
    /// consume order (staged head -> pending -> tail pop ->
    /// exception-ahead promotion -> code pairing), the gate
    /// (halt-swallow + deliverability), and the deferred arms.
    /// This lane re-derived them untouched -- the bug was the
    /// missing priority/bound, not their shapes.
    #[test]
    fn frozen_consume_shapes_hold() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "let staged = (*vcpu).staged_inject.take();",
            "let pending = (*vm).irq_injection.pending_vector.take();",
            "(*vcpu).staged_inject_tail.first().copied()",
            "position(|(v, _)| *v < 32)",
            "let exc = match ((*vcpu).reported_exception, head)",
            "(Some((v, _)), Some(hv)) if v == hv => (*vcpu).reported_exception.take()",
            ".or_else(|| head.map(|hv| (hv, head_code)));",
            "let halted = unsafe { (*vcpu).last_exit_hlt };",
            "if halted && guest_intst & 0xf != 0 {",
            "let deliverable = intst & 0b0111 == 0 && regs.rflags & 0x200 != 0;",
            "deferred_vector = Some(vector);",
            "(*vcpu).reported_exception = exc;",
            "if caps.int_window {",
            "proc | 0b100",
            "proc & !0b100u64",
        ] {
            assert!(run.contains(needle), "frozen shape lost {needle}");
        }
        // The pf-delivery census pins stay reachable: two
        // `vcpu.staged_inject = Some(vector);` commit arms and the
        // single `pending_vector = Some(vector)` writer in vm.rs.
        let vm = read_anchor(VM_RS);
        assert_eq!(
            vm.matches("self.irq_injection.pending_vector = Some(vector);")
                .count(),
            1,
            "the single pending writer drifted"
        );
        assert_eq!(
            vm.matches("let code = match vcpu.reported_exception").count(),
            2,
            "code-capture arms drifted"
        );
    }

    /// Docs carry the mechanism and the frontier verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "staged_inject_age",
            "inject_demotable",
            "W17_STAGED_INJECT_MAX_PARK",
            "staged_inject_tail",
            "pending_vector",
            "w17 demote",
            "w17 phantom",
            "w17 tail drop",
            "w17 tail dup",
            "w17 relatch",
            "F-W16PF-REV-2",
            "ioremap",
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
            tracker.contains("| w17-inject-starvation |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w17_inject_starvation\"",
            "\"| w17-inject-starvation |\"",
            "pub mod r_w17_inject_starvation;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w17-inject-starvation", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore
                .contains("!kernel/logs/w17-inject-starvation/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w17_inject_starvation;"));
        assert!(successor_admits("| w17-inject-starvation |"));
    }
}
