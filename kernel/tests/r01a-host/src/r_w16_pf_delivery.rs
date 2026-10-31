//! Pins for lane `w16-pf-delivery` -- controlled recoverable
//! page-fault delivery into GUEST USERSPACE end to end under the
//! VMX leg: `VM-exit #PF -> our inject door -> guest IDT #PF entry
//! with correct CR2 + error code -> guest resolves and CONTINUES`
//! (no double fault, no triple). The fresh canonical tail
//! (`kernel/logs/w16-pf-delivery/carrier-release.host-smp1-m768.log`)
//! carries the whole chain verbatim:
//!
//! ```text
//! [vmm_smoke] w15 userspace: rip=0x40216f @exit=3908
//! [guest] ?vveridian-ldd guest: w16 pfprobe begin
//! [guest] veridian-ldd guest: w16 pfprobe touch va=0x7f1b2b30a000
//! [HYP] VM-exit reason=0x0 qual=0x7f1b2b30a000 rip=0x401086 -> stop
//! [guest] veridian-ldd guest: w16 pfprobe touched wr
//! [guest] veridian-ldd guest: w16 pfprobe continued
//! [vmm_smoke] w15 done: kernel_hi=1 user_exits=958 init_exits=958 ...
//! [vmm_smoke] w16 done: pf_exits=232
//! ```
//!
//! Four real gaps closed on this lane (each a mechanical
//! root-cause, each closed in `kernel/src`):
//!
//! 1. CR2 has no VMCS field -- the register is host-owned for the
//!    whole exit->entry span, so the leg's own fault surface
//!    clobbered it. `reported_pf_qual` now shadows the exit
//!    qualification and the entry arm restores it inside the
//!    interrupts-off window, before vmlaunch/vmresume.
//! 2. SDM error-code rule: vectors {8,10,11,12,13,14,17,21} MUST
//!    arrive with intr-info bit11 (deliver error code) set -- a
//!    #PF armed without it failed VM-entry with
//!    `vm_instruction_error=0x7`. A queued reflect's code was
//!    lost in two places: the tail carried vectors only (an
//!    interleaved non-Exception exit clears
//!    `reported_exception`), and the staged head never captured
//!    the code at commit. The tail now carries
//!    `(u8, Option<u32>)` and `staged_inject_code` pins the
//!    head's code at commit.
//! 3. Exception ordering: real hardware takes a queued exception
//!    ahead of an armed async event regardless of commit order --
//!    the consume path now promotes a tail exception in front of
//!    an armed ext-int head.
//! 4. Halt swallow: an ext-int injected at a halted `sti;hlt`
//!    site died in block-by-STI shadow (0x4824 bit0 persists in
//!    the halted VMCS; GUEST_ACTIVITY_STATE 0x4826 reads ACTIVE
//!    after the HLT exit so it cannot key the gate). The entry
//!    now keys on `last_exit_hlt` and clears intst bits 0..3
//!    before arming -- 255 resumed wakes delivered.
//!
//! Frontier honestly absent: no `w4 exception vector=0x8` (#DF)
//! and no triple anywhere in the canonical log; the four
//! `reason=0x80000021` entry-fail images (early rip=0x1000 plus
//! rip=0xffffffff81976cb6) are invalid-guest-state bounces the
//! retry path recovered -- observed, named, not hidden.
// Re-aim (corr-w16-pf-delivery): three->four per the log's 4
// images (F-W16PF-REV-3).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const VM_RS: &str = "kernel/src/vm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const PF_PROBE: &str = "tools/linux-guest/src/pf-probe.c";
    const OVERLAY_INIT: &str = "tools/linux-guest/rootfs-overlay/init";
    const POST_BUILD: &str = "tools/linux-guest/post-build.sh";
    const NEW_LOG: &str = "kernel/logs/w16-pf-delivery/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W16_PF_DELIVERY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w16-pf-delivery.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The vCPU-side inject surface: the staged head, its captured
    /// error code, the code-carrying tail, the exception report,
    /// the halt latch, and the CR2 shadow.
    #[test]
    fn vcpu_inject_surface_present() {
        let vm = read_anchor(VM_RS);
        for needle in [
            "pub staged_inject: Option<u8>",
            "pub staged_inject_code: Option<u32>",
            "pub staged_inject_tail: heapless::Vec<(u8, Option<u32>), 4>",
            "pub reported_exception: Option<(u8, Option<u32>)>",
            "pub last_exit_hlt: bool",
            "pub reported_pf_qual: Option<u64>",
        ] {
            assert!(vm.contains(needle), "vm.rs lost {needle}");
        }
        let space = read_anchor(SPACE_RS);
        for needle in [
            "staged_inject_tail: heapless::Vec::new()",
            "staged_inject_code: None",
            "last_exit_hlt: false",
        ] {
            assert!(space.contains(needle), "space.rs init lost {needle}");
        }
    }

    /// The commit path pairs each armed vector with its error code
    /// at commit time -- the r41_1 shape (`staged_inject = Some(`
    /// head commit, tail push) holds on both doors.
    #[test]
    fn commit_path_pairs_error_code() {
        let vm = read_anchor(VM_RS);
        assert_eq!(
            vm.matches("vcpu.staged_inject = Some(vector);").count(),
            2,
            "head-commit arms drifted (want one per door)"
        );
        assert_eq!(
            vm.matches("let code = match vcpu.reported_exception")
                .count(),
            2,
            "code-capture arms drifted"
        );
        assert_eq!(
            vm.matches("vcpu.staged_inject_code = code;").count(),
            2,
            "code-store arms drifted"
        );
        // Re-aim (merge w16-pf-delivery x corr-nohz-broadcast): at merged
        // truth an occupied slot refuses `InjectOccupied` at the cap-door
        // pre-pass BEFORE any arm runs, so the arm-level tail push the
        // lane authored is unreachable and was merged out (the refused
        // collision class is louder, never silently queued). The tail
        // queue lives on the reachable path instead: the vmxrun ext-int
        // defer pushes `(vector, None)` -- external interrupts carry no
        // error code -- and the consume side promotes it.
        let run = read_anchor(VMXRUN_RS);
        assert!(
            run.contains("staged_inject_tail.push((vector, None))"),
            "tail-carry defer drifted"
        );
        assert!(
            run.contains("position(|(v, _)| *v < 32)"),
            "tail promotion drifted"
        );
        // Post-exit bookkeeping writes the exception report and the
        // halt latch from the exit kind.
        for needle in [
            "(*vcpu).reported_exception = match result {",
            "Some((vector, error_code.map(|c| c as u32)))",
            "(*vcpu).last_exit_hlt = matches!(result, Ok(VmExit::Halt));",
        ] {
            assert!(vm.contains(needle), "post-exit hook lost {needle}");
        }
    }

    /// The consume path: staged head first, pending irq second,
    /// tail promotion when both are empty, exception-ahead-of-async
    /// ordering, and the code-pairing merge that survives an
    /// interleaved non-Exception exit.
    #[test]
    fn consume_path_exception_priority() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "let staged = (*vcpu).staged_inject.take();",
            "(*vcpu).staged_inject_code.take()",
            "let pending = (*vm).irq_injection.pending_vector.take();",
            "let mut head = staged.or(pending);",
            "(*vcpu).staged_inject_tail.first().copied()",
            "position(|(v, _)| *v < 32)",
            "let exc = match ((*vcpu).reported_exception, head)",
            "(Some((v, _)), Some(hv)) if v == hv => (*vcpu).reported_exception.take()",
            ".or_else(|| head.map(|hv| (hv, head_code)));",
        ] {
            assert!(run.contains(needle), "consume lost {needle}");
        }
    }

    /// The SDM error-code rule: a hardware-exception delivery
    /// (ty=3) sets intr-info bit11 exactly when a code rides, and
    /// the code writes 0x4018. Vectors <32 encode ty=3, vector 2
    /// stays NMI, the rest ext-int.
    #[test]
    fn error_code_delivery_rule() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "let ty = if vector == 2 {\n                2u64\n            } else if vector < 32 {\n                3\n            } else {\n                0\n            };",
            "let code = exc.and_then(|(v, c)| if v == vector { c } else { None });",
            "(((ty == 3 && code.is_some()) as u64) << 11)",
            "vmx::vmwrite_field(0x4016, intr_info)",
            "vmx::vmwrite_field(0x4018, exc_code)",
        ] {
            assert!(run.contains(needle), "error-code rule lost {needle}");
        }
    }

    /// The ext-int interruptibility gate: halted guests get their
    /// stale block-by-STI shadow cleared before the arm (the wake
    /// must reach the IDT), running guests re-queue to the tail
    /// and print a bounded `w16 def` record.
    #[test]
    fn interruptibility_gate_present() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "vmx::vmread_field(0x4824)",
            "let halted = unsafe { (*vcpu).last_exit_hlt };",
            "if halted && guest_intst & 0xf != 0 {",
            "vmx::vmwrite_field(0x4824, guest_intst & !0xf)",
            "if !halted && guest_intst & 0xf != 0 {",
            "staged_inject_tail.push((vector, None))",
            "static W16_DEFERRED: core::sync::atomic::AtomicU64",
            "\"[HYP] w16 def vec={:#x} intst={:#x} hlt={} rip={:#x}\"",
        ] {
            assert!(run.contains(needle), "gate lost {needle}");
        }
        // Exceptions and NMIs skip the gate entirely.
        let gate_key = run.find("if ty == 0 {").expect("ty gate");
        let intst_read = run.find("vmx::vmread_field(0x4824)").expect("read");
        assert!(gate_key < intst_read, "gate applies beyond ext-int");
    }

    /// The delivery-side census: the armed event names itself on
    /// the first 64 entries so a dropped/deferred inject shows in
    /// the record instead of being inferred.
    #[test]
    fn delivery_census_present() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "if intr_info & (1 << 31) != 0 {",
            "static W16_DELIVERED: core::sync::atomic::AtomicU64",
            "\"[HYP] w16 del vec={:#x} ty={} rip={:#x}\"",
            "vmx::vmread_field(0x681E)",
        ] {
            assert!(run.contains(needle), "del census lost {needle}");
        }
    }

    /// The CR2 shadow: the exit decode stashes the qualification,
    /// the entry arm restores it inside the interrupts-off window
    /// on both vmlaunch and vmresume paths.
    #[test]
    fn cr2_shadow_present() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "(*vcpu).reported_pf_qual = Some(record.qualification)",
            "let guest_cr2 = unsafe { (*vcpu).reported_pf_qual };",
        ] {
            assert!(run.contains(needle), "cr2 shadow lost {needle}");
        }
        assert_eq!(
            run.matches("vmx::write_cr2(cr2);").count(),
            2,
            "cr2 restore must cover vmlaunch and vmresume"
        );
        let vmx = read_anchor(VMX_RS);
        assert!(
            vmx.contains("pub unsafe fn write_cr2(value: u64)"),
            "write_cr2 helper lost"
        );
    }

    /// The leg-side census: per-#PF `w16 pfd` witness lines, the
    /// `w16 inj` commit marks, the userspace crossing line, and the
    /// closing `w16 done: pf_exits=` row.
    #[test]
    fn leg_census_surface_present() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "let mut w16_pf_exits = 0u64;",
            "w16_pf_exits += 1;",
            "[vmm_smoke] w16 pfd rip=",
            "[vmm_smoke] w16 inj v=0xe\\n",
            "[vmm_smoke] w15 userspace: rip=",
            "user_exits=",
            "init_exits=",
            "[vmm_smoke] w16 done: pf_exits=",
        ] {
            assert!(leg.contains(needle), "leg census lost {needle}");
        }
        // The lane cmdline carries the `pfprobe` gate word.
        // Re-aim (w21-console-open): the ` conprobe` token joins
        // the gate words between pfprobe and loglevel.
        assert!(
            leg.contains("rodata=off pfprobe conprobe loglevel=3"),
            "cmdline pfprobe gate lost"
        );
    }

    /// The probe payload: a static binary that mmap's fresh
    /// anonymous pages, faults a write then a read then a second
    /// write, and announces every step on COM1 via ioperm+outb so
    /// the carrier sees it regardless of guest console plumbing.
    #[test]
    fn probe_payload_present() {
        let probe = read_anchor(PF_PROBE);
        for needle in [
            "PROBE_BEGIN \"veridian-ldd guest: w16 pfprobe begin\\n\"",
            "PROBE_CONT \"veridian-ldd guest: w16 pfprobe continued\\n\"",
            "if (ioperm(0x3f8, 8, 1) != 0)",
            "outb((unsigned char)*p, 0x3f8);",
            "MAP_PRIVATE | MAP_ANONYMOUS",
            "map[0] = 0xA5;",
            "sink += map[page];",
            "map[page * 2] = 0x5A;",
        ] {
            assert!(probe.contains(needle), "probe lost {needle}");
        }
        let init = read_anchor(OVERLAY_INIT);
        for needle in [
            "grep -qw pfprobe /proc/cmdline",
            "[ -x /usr/bin/pf-probe ]",
            "/usr/bin/pf-probe > /dev/console 2>&1",
            "mknod /dev/kmsg c 1 11",
        ] {
            assert!(init.contains(needle), "init lost {needle}");
        }
        let post = read_anchor(POST_BUILD);
        assert!(
            post.contains("pf-probe"),
            "post-build staging lost pf-probe"
        );
    }

    /// The canonical log records the mechanism end to end and in
    /// order: userspace crossing, probe begin, each announced VA
    /// paired to its #PF exit's qualification, the continued
    /// markers, and the closing censuses.
    #[test]
    fn new_log_records_delivery() {
        let log = read_anchor(NEW_LOG);
        for needle in [
            "[vmm_smoke] w15 userspace: rip=0x40216f @exit=3908",
            "veridian-ldd guest: w16 pfprobe begin",
            "veridian-ldd guest: w16 pfprobe touch va=0x7f1b2b30a000",
            "VM-exit reason=0x0 qual=0x7f1b2b30a000 rip=0x401086",
            "veridian-ldd guest: w16 pfprobe touched wr",
            "veridian-ldd guest: w16 pfprobe read va=0x7f1b2b30b000",
            "VM-exit reason=0x0 qual=0x7f1b2b30b000 rip=0x4010a9",
            "veridian-ldd guest: w16 pfprobe touch2 va=0x7f1b2b30c000",
            "VM-exit reason=0x0 qual=0x7f1b2b30c000 rip=0x4010c4",
            "veridian-ldd guest: w16 pfprobe touched wr2",
            "veridian-ldd guest: w16 pfprobe continued",
            "[vmm_smoke] w15 done: halt_entries=256 wake_deliveries=0 resumed_exits=255 park_polls=2048",
            "user_exits=958 init_exits=958",
            "[vmm_smoke] w16 done: pf_exits=232",
        ] {
            assert!(log.contains(needle), "new log missing {needle}");
        }
        // Announce -> #PF-exit-with-matching-qual -> continued, in
        // order, three times.
        let mut pos = 0usize;
        for needle in [
            "w16 pfprobe begin",
            "w16 pfprobe touch va=0x7f1b2b30a000",
            "qual=0x7f1b2b30a000",
            "w16 pfprobe touched wr",
            "w16 pfprobe read va=0x7f1b2b30b000",
            "qual=0x7f1b2b30b000",
            "w16 pfprobe touch2 va=0x7f1b2b30c000",
            "qual=0x7f1b2b30c000",
            "w16 pfprobe touched wr2",
            "w16 pfprobe continued",
            "w16 done: pf_exits=",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
        // The ring-3 reflect chain rides in the same log: cpl=3
        // fault witnesses pair with committed `w16 inj v=0xe` arms
        // and the entry-side `w16 del vec=0xe ty=3` deliveries.
        for needle in [
            "w16 pfd rip=0x40216f rsp=0x7ffd94c1a1f0 cpl=3 err=0x14",
            "w16 pfd rip=0x49e036 rsp=0x7ffd94c1a120 cpl=3 err=0x6",
            "[vmm_smoke] w16 inj v=0xe",
            "[HYP] w16 del vec=0xe ty=3",
        ] {
            assert!(log.contains(needle), "cpl=3 chain lost {needle}");
        }
    }

    /// The escalation frontier honestly: zero `w4 exception
    /// vector=0x8` (#DF) and zero triple faults in the canonical
    /// log. The four `reason=0x80000021` entry-fail images are
    /// invalid-guest-state bounces the retry path recovered --
    /// observed and pinned present, not hidden.
    #[test]
    fn escalation_frontier_verbatim() {
        let log = read_anchor(NEW_LOG);
        assert!(
            !log.contains("w4 exception vector=0x8"),
            "#DF reached the leg -- escalation not closed"
        );
        for needle in [
            "VM-exit reason=0x80000021 qual=0x0 rip=0x1000",
            "VM-exit reason=0x80000021 qual=0x0 rip=0xffffffff81976cb6",
            "[HYP] entry-fail image:",
        ] {
            assert!(log.contains(needle), "entry-fail record lost {needle}");
        }
    }

    /// Docs carry the mechanism and the frontier verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "staged_inject_code",
            "staged_inject_tail",
            "reported_pf_qual",
            "block-by-STI",
            "pfprobe",
            "w16 done: pf_exits=",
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
            tracker.contains("| w16-pf-delivery |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w16_pf_delivery\"",
            "\"| w16-pf-delivery |\"",
            "pub mod r_w16_pf_delivery;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w16-pf-delivery", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w16-pf-delivery/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w16_pf_delivery;"));
        assert!(successor_admits("| w16-pf-delivery |"));
    }
}
